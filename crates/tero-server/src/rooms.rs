use crate::api::{App, Member, Server};
use anyhow::{Context, Result, ensure};
use axum::{
    extract::{
        Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tero_multiplayer::Room;
use tero_protocol::{Frame, decode, encode, id, now};
use tokio::sync::{Mutex, mpsc, watch};
type Tx = mpsc::Sender<Frame>;
pub type Rooms = Mutex<BTreeMap<String, Live>>;
#[derive(Clone)]
pub enum Change {
    Member(String),
    Team,
    Logs(String),
}
pub async fn subscribe(
    State(s): State<App>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let mut access = s.access_updates.subscribe();
    let m = s
        .auth(&headers)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let mut changes = s.changes.subscribe();
    Ok(ws.max_message_size(1024).on_upgrade(move|mut sock|async move{
        let mut tick=tokio::time::interval(std::time::Duration::from_secs(15));
        loop{
            let message=tokio::select!{
                biased;
                _=access.changed()=>{
                    if s.auth(&headers).await.is_err(){break}
                    continue
                },
                _=tick.tick()=>{
                    if s.auth(&headers).await.is_err(){break}
                    Message::Ping(Default::default())
                },
                msg=sock.recv()=>match msg{Some(Ok(Message::Ping(_)|Message::Pong(_)))=>continue,_=>break},
                event=changes.recv()=>match event{
                    Ok(Change::Member(id)) if id!=m.id=>continue,
                    Ok(Change::Team) if m.grant.role=="Personal"=>continue,
                    Ok(Change::Logs(host))=>{
                        if !s.permits(&m,&host,"logs").await{continue}
                        Message::Text("logs".into())
                    }
                    _=>Message::Text("refresh".into())
                }
            };
            if !matches!(tokio::time::timeout(std::time::Duration::from_secs(5),sock.send(message)).await,Ok(Ok(()))){break}
        }
    }))
}
pub struct Live {
    host: String,
    room: Room,
    clients: BTreeMap<String, Tx>,
    input: Tx,
    snapshot: Option<vt100::Parser>,
    size: (u32, u32),
    reconnect: BTreeMap<String, i64>,
}
impl Live {
    fn remove_guest(&mut self, id: &str) {
        self.reconnect.remove(id);
        self.room.remove(id);
        self.clients.remove(id);
        if self.room.invites.is_empty() {
            self.snapshot = None;
        }
    }

    fn expire(&mut self, at: i64) {
        let expired: Vec<_> = self
            .room
            .invites
            .iter()
            .filter(|(id, (_, end))| {
                *end <= at || self.reconnect.get(*id).is_some_and(|until| *until <= at)
            })
            .map(|(id, _)| id.clone())
            .collect();
        if !expired.is_empty() {
            for id in expired {
                self.remove_guest(&id);
            }
            self.members();
        }
    }

    fn visible(&self, m: &Member, hosts: &[Value], at: i64) -> bool {
        if !m.grant.active_at(at) {
            return false;
        }
        if m.grant.admin() {
            return true;
        }
        if !self.room.allowed(&m.id, at) {
            return false;
        }
        let right = room_right(&self.host, self.room.owner == m.id);
        if self.host == "personal" {
            return m.grant.permits("personal", "", right);
        }
        hosts.iter().any(|h| {
            h["id"] == self.host
                && h["rights"]
                    .as_array()
                    .is_some_and(|rights| rights.iter().any(|v| v == right))
        })
    }

    fn send(&mut self, frame: Frame) {
        let mut dropped = vec![];
        self.clients.retain(|id, tx| {
            let sent = tx.try_send(frame.clone()).is_ok();
            if !sent {
                dropped.push(id.clone());
            }
            sent
        });
        for id in dropped {
            if id == self.room.owner {
                self.clients.clear();
                return;
            }
            self.remove_guest(&id);
        }
    }
    fn output(&mut self, data: Vec<u8>) {
        self.expire(now());
        if !self.room.invites.is_empty() {
            self.snapshot
                .get_or_insert_with(|| {
                    vt100::Parser::new(
                        (self.size.1 as u16).try_into().unwrap(),
                        (self.size.0 as u16).try_into().unwrap(),
                        0,
                    )
                })
                .process(&data);
        } else {
            self.snapshot = None;
        }
        self.send(Frame::Output { data: encode(data) })
    }
    fn members(&mut self) {
        self.send(self.room.members())
    }
}

pub async fn revoke(rooms: &Rooms, member: &str) {
    rooms.lock().await.retain(|_, live| {
        if live.room.owner == member {
            return false;
        }
        if live.room.invites.contains_key(member) {
            live.remove_guest(member);
            live.members();
        }
        true
    });
}

fn room_right(host: &str, owner: bool) -> &'static str {
    match (owner, host) {
        (false, _) => "view",
        (true, "personal") => "share",
        (true, _) => "ssh",
    }
}

pub async fn list(s: &Server, m: &Member, hosts: &[Value]) -> Value {
    let at = now();
    Value::Array(s.rooms.lock().await.iter()
        .filter(|(_,r)| r.visible(m, hosts, at))
        .map(|(key,r)|json!({"id":key,"host":r.host,"owner":r.room.owner,"online":r.room.online,"control":r.room.control})).collect())
}
pub async fn upgrade(
    State(s): State<App>,
    Path((host, key)): Path<(String, String)>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let access = s.access_updates.subscribe();
    let m = s
        .auth(&headers)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let right = room_right(&host, key == "new");
    if !s.permits(&m, &host, right).await {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(ws
        .max_message_size(524288)
        .on_upgrade(move |sock| async move {
            let _ = session(sock, s, headers, m, host, key, access).await;
        }))
}
async fn session(
    mut sock: WebSocket,
    s: App,
    h: HeaderMap,
    m: Member,
    host: String,
    mut key: String,
    mut access: watch::Receiver<()>,
) -> Result<()> {
    let owner = key == "new";
    let (release, start) = tokio::sync::oneshot::channel::<()>();
    let (tx, mut rx) = mpsc::channel(128);
    if owner {
        key = id();
        let (input, mut feed) = mpsc::channel(128);
        if host != "personal" {
            let link = s.host(&host).await?.connect().await?;
            let mut ch = link.shell(100, 30).await?;
            let store = s.clone();
            let k = key.clone();
            tokio::spawn(async move {
                let _link = link;
                if start.await.is_err() {
                    return;
                }
                loop {
                    tokio::select! {
                    frame=feed.recv()=>match frame{
                    _ if feed.is_closed()=>break,
                    Some(Frame::Input{data})=>{if let Ok(bytes)=decode(&data)&&ch.data_bytes(bytes).await.is_err(){break}}
                    Some(Frame::Size{cols,rows}) if ch.window_change(cols,rows,0,0).await.is_err()=>break,
                    None=>break,_=>()
                    },
                    msg=ch.wait()=>match msg{
                    Some(tero_ssh::Message::Data{data}|tero_ssh::Message::ExtendedData{data,..})=>{
                    let mut rooms=store.rooms.lock().await;let Some(l)=rooms.get_mut(&k) else{break};l.output(data.to_vec());}
                    None|Some(tero_ssh::Message::Close|tero_ssh::Message::Eof)=>break,_=>()
                    }
                    }
                }
                store.rooms.lock().await.remove(&k);
            });
        }
        let mut rooms = s.rooms.lock().await;
        ensure!(rooms.len() < 512, "Room limit");
        rooms.insert(
            key.clone(),
            Live {
                host: host.clone(),
                room: Room::new(m.id.clone()),
                clients: Default::default(),
                input,
                snapshot: None,
                size: (100, 30),
                reconnect: BTreeMap::new(),
            },
        );
    }
    {
        let mut rooms = s.rooms.lock().await;
        let r = rooms.get_mut(&key).context("Room")?;
        r.expire(now());
        ensure!(
            r.host == host
                && r.room.allowed(&m.id, now())
                && !r.clients.contains_key(&m.id)
                && owner == (r.room.owner == m.id),
            "Invitation"
        );
        tx.try_send(Frame::Room { id: key.clone() })?;
        if !owner {
            tx.try_send(Frame::Size {
                cols: r.size.0,
                rows: r.size.1,
            })?;
            if let Some(snapshot) = &r.snapshot {
                for part in snapshot.screen().state_formatted().as_bytes().chunks(65536) {
                    tx.try_send(Frame::Output { data: encode(part) })?;
                }
            }
        }
        r.reconnect.remove(&m.id);
        r.clients.insert(m.id.clone(), tx);
        r.room.online.insert(m.id.clone());
        r.members();
    }
    let _ = release.send(());
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(2));
    let mut last_packet = tokio::time::Instant::now();
    let _ = s.audit(&m.id, "join", &key).await;
    let mut transport_lost = false;
    loop {
        tokio::select! {
        biased;
        _=async {tokio::select! { _=tick.tick()=>(), _=access.changed()=>() }}=>{
        let Ok(current)=s.auth(&h).await else{break};
        let right=room_right(&host,owner);
        if !s.permits(&current,&host,right).await{break}
        let mut rooms=s.rooms.lock().await;
        let Some(r)=rooms.get_mut(&key)else{break};
        r.expire(now());
        if rx.is_closed() || !r.room.allowed(&m.id,now()) {break}
        drop(rooms);
        if last_packet.elapsed().as_secs() > 15 || !matches!(tokio::time::timeout(std::time::Duration::from_secs(3),sock.send(Message::Ping(Default::default()))).await,Ok(Ok(()))) {
            transport_lost=true;
            break
        }
        }
        msg=rx.recv()=>{let Some(f)=msg else{break};
        if rx.is_closed(){break}
        if !matches!(tokio::time::timeout(std::time::Duration::from_secs(4),sock.send(Message::Text(serde_json::to_string(&f).unwrap_or_default().into()))).await,Ok(Ok(()))){transport_lost=true;break}}
        msg=sock.recv()=>{
        let Some(Ok(msg))=msg else{transport_lost=true;break};if matches!(msg,Message::Close(_)){break}
        last_packet=tokio::time::Instant::now();
        let Message::Text(text)=msg else{continue};
        let Ok(frame)=serde_json::from_str::<Frame>(&text)else{break};
        if matches!(frame,Frame::Invite{..}|Frame::Kick{..})&&(!owner||!s.permits(&m,&host,"share").await){continue}
        if let Frame::Invite{ref member,ref mode,..} = frame {
            let Ok(Some(row))=s.db.query_opt("SELECT rights FROM access_keys WHERE id=$1 AND NOT revoked",&[member]).await else{continue};
            let Ok(grant)=serde_json::from_value(row.get(0)) else{continue};
            let guest=Member{id:member.clone(), grant};
            if !guest.grant.active_at(now()) || !s.permits(&guest,&host,"view").await ||
                (mode!="view" && !s.permits(&guest,&host,"control").await){
                if let Some(tx)=s.rooms.lock().await.get(&key).and_then(|r|r.clients.get(&m.id)){
                    let _=tx.try_send(Frame::Notice{text:"Нет доступа / Access denied".into()});
                }
                continue
            }
        }
        if matches!(frame,Frame::Input{..})&&!owner&&!s.permits(&m,&host,"control").await{continue}
        let mut all=s.rooms.lock().await;let Some(r)=all.get_mut(&key)else{break};
        r.expire(now());
        if rx.is_closed() || !r.room.allowed(&m.id,now()){break}
        let mut audit=None;
        match frame{
        Frame::Input{ref data} if r.room.write(&m.id,now())&&data.len()<=131072=>{
        let dest=if host=="personal"{r.clients.get(&r.room.owner)}else{Some(&r.input)};
        if !dest.is_some_and(|t|t.try_send(frame).is_ok()){break}
        }
        Frame::Output{data} if owner&&host=="personal"=>{if let Ok(b)=decode(&data)&&b.len()<=131072{r.output(b)}}
        Frame::Size{cols,rows} if owner&&(1..=600).contains(&cols)&&(1..=300).contains(&rows)=>{
        if let Some(v)=r.snapshot.as_mut(){v.set_size((rows as u16).try_into().unwrap(),(cols as u16).try_into().unwrap());}
        r.size=(cols,rows);if host!="personal"&&r.input.try_send(frame.clone()).is_err(){break}r.send(frame)}
        Frame::Invite{member,mode,seconds} if owner=>{
        if r.room.invite(&m.id,member.clone(),mode.clone(),seconds,now()){r.reconnect.remove(&member);audit=Some(format!("{mode}/{member}"));r.members()}}
        Frame::Kick{member} if owner&&member!=m.id=>{r.remove_guest(&member);audit=Some(format!("remove/{member}"));r.members()}
        Frame::Request=>{if let Some(t)=r.clients.get(&r.room.owner){let _=t.try_send(Frame::Notice{text:format!("Control · {}",m.id)});}}
        Frame::Leave=>break,_=>()
        }
        drop(all);if let Some(action)=audit{let _=s.changes.send(Change::Team);let _=s.audit(&m.id,&action,&key).await;}
        }
        }
    }
    let mut all = s.rooms.lock().await;
    if owner {
        all.remove(&key);
    } else if !rx.is_closed()
        && let Some(r) = all.get_mut(&key)
    {
        // The only sender belongs to this connection. A closed receiver may
        // already have been replaced by a fresh invitation for the same key.
        let grace = if transport_lost {
            r.room.invites.get(&m.id).map(|(_, end)| *end)
        } else {
            None
        };
        if let Some(end) = grace.filter(|end| *end > now()) {
            // Keep the post-invitation snapshot, never the right to type.
            r.clients.remove(&m.id);
            r.room.remove(&m.id);
            r.room.invites.insert(m.id.clone(), ("view".into(), end));
            r.reconnect.insert(m.id.clone(), now() + 30);
        } else {
            r.remove_guest(&m.id);
        }
        r.members()
    }
    drop(all);
    let _ = s.changes.send(Change::Team);
    s.audit(&m.id, "leave", &key).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tero_policy::Grant;

    fn live(host: &str) -> (Live, mpsc::Receiver<Frame>) {
        let (owner, output) = mpsc::channel(16);
        (
            Live {
                host: host.into(),
                room: Room::new("owner".into()),
                clients: BTreeMap::from([("owner".into(), owner)]),
                input: mpsc::channel(16).0,
                snapshot: None,
                size: (100, 30),
                reconnect: BTreeMap::new(),
            },
            output,
        )
    }

    fn invite(live: &mut Live, control: bool) -> mpsc::Receiver<Frame> {
        let mode = if control { "control" } else { "view" };
        assert!(
            live.room
                .invite("owner", "guest".into(), mode.into(), 60, now())
        );
        live.room.online.insert("guest".into());
        let (sender, receiver) = mpsc::channel(16);
        live.clients.insert("guest".into(), sender);
        receiver
    }

    #[test]
    fn room_catalog_requires_current_host_rights_and_an_invitation() {
        let (mut session, _owner) = live("node");
        let mut guest = Member {
            id: "guest".into(),
            grant: Grant {
                role: "Viewer".into(),
                groups: vec!["group".into()],
                ..Default::default()
            },
        };
        let hosts = [json!({"id":"node","rights":["view"]})];
        let at = now();
        assert!(!session.visible(&guest, &hosts, at));
        let _guest = invite(&mut session, false);
        assert!(session.visible(&guest, &hosts, at));
        assert!(!session.visible(&guest, &[], at));
        assert!(!session.visible(&guest, &[json!({"id":"node","rights":["logs"]})], at));
        guest.grant.expires = at;
        assert!(!session.visible(&guest, &hosts, at));
        guest.grant.expires = 0;
        session.host = "personal".into();
        assert!(!session.visible(&guest, &hosts, at));
        guest.grant.hosts.push("personal".into());
        assert!(session.visible(&guest, &[], at));
    }

    #[test]
    fn last_guest_leave_forgets_snapshot_before_next_invite() {
        let (mut session, _owner) = live("personal");
        session.output(b"private".to_vec());
        assert!(session.snapshot.is_none());
        let first = invite(&mut session, true);
        session.output(b"first share".to_vec());
        assert!(session.snapshot.is_some());
        session.remove_guest("guest");
        assert!(first.is_closed());
        let second = invite(&mut session, false);
        assert!(session.snapshot.is_none());
        session.output(b"second share".to_vec());
        let screen = session.snapshot.as_ref().unwrap().screen().contents();
        assert_eq!(screen, "second share");
        session.expire(now() + 60);
        assert!(second.is_closed());
        assert!(session.snapshot.is_none());
        assert_eq!(session.room.control, "owner");
    }

    #[tokio::test]
    async fn revoking_controller_returns_control_and_revoking_owner_closes_room() {
        let (mut session, owner) = live("node");
        let guest = invite(&mut session, true);
        session.output(b"shared".to_vec());
        let rooms = Rooms::new(BTreeMap::from([("room".into(), session)]));
        revoke(&rooms, "guest").await;
        assert!(guest.is_closed());
        assert!(!owner.is_closed());
        {
            let mut all = rooms.lock().await;
            let session = all.get_mut("room").unwrap();
            assert!(session.room.write("owner", now()));
            assert!(!session.room.allowed("guest", now()));
            assert!(session.snapshot.is_none());
        }
        revoke(&rooms, "owner").await;
        assert!(owner.is_closed());
        assert!(rooms.lock().await.is_empty());
    }
}
