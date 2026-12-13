use anyhow::{Result, ensure};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use std::time::Duration;
pub const PROBE: &str = r#"export LC_ALL=C
if [ -r /etc/os-release ]; then . /etc/os-release; else ID=$(uname -s); fi
if command -v pveversion >/dev/null; then ID=proxmox; fi
echo "os $ID"
if [ ! -r /proc/stat ]; then exit 0; fi
awk '/^MemTotal:/{t=$2}/^MemAvailable:/{a=$2}/^SwapTotal:/{s=$2}/^SwapFree:/{f=$2}END{if(t&&a)print "ram",int((t-a)*100/t),int((t-a)/1024),int(t/1024);if(s)print "swap",int((s-f)/1024),int(s/1024)}' /proc/meminfo
awk '{print "uptime",int($1/60)}' /proc/uptime
awk '{print "load",$1,$2,$3}' /proc/loadavg
df -Ph / | awk 'NR==2{print "disk",$3,$2,$5}'
awk 'NR>2&&$1!="lo:"{r+=$2;t+=$10}END{print "net",int(r/1048576),int(t/1048576)}' /proc/net/dev
if command -v nvidia-smi >/dev/null;then nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits|head -1|sed 's/^/gpu /';fi
for p in /sys/class/drm/card*/device/gpu_busy_percent;do if [ -r "$p" ];then echo "gpu $(cat "$p")%";fi;done
systemctl list-units --type=service --state=running --no-legend --no-pager 2>/dev/null | awk '$1~/\.service$/{print "unit",$1}' | head -100
for project in "$HOME"/.tero/tero-??????????; do
 if [ -f "$project/.git/tero-installed" ]; then
  case "$(cat "$project/.git/tero-installed")" in
    compose) echo "compose ${project##*/}";;
    image) echo "image ${project##*/}";;
  esac
 fi
done
docker ps --format 'container {{.Names}}' 2>/dev/null | head -100
readcpu(){ awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8+$9,$5+$6;exit}' /proc/stat; }
a=$(readcpu); sleep 0.3; b=$(readcpu)
echo "$a $b" | awk '$3>$1{print "cpu",int(100*(1-($4-$2)/($3-$1)))}'
"#;
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Sample {
    pub os: String,
    pub ram: Option<u32>,
    pub cpu: Option<u32>,
    pub gpu: String,
    pub disk: String,
    pub memory: String,
    pub swap: String,
    pub net: String,
    pub uptime: String,
    pub load: String,
    pub services: Vec<String>,
}
impl Sample {
    pub fn parse(raw: &str) -> Self {
        let mut s = Sample::default();
        for l in raw.lines() {
            let Some((k, v)) = l.split_once(' ') else {
                continue;
            };
            let mut w = v.split_whitespace();
            match k {
                "os" => s.os = v.into(),
                "ram" => {
                    s.ram = w.next().and_then(|v| v.parse().ok());
                    s.memory = w.collect::<Vec<_>>().join(" / ")
                }
                "cpu" => s.cpu = v.parse().ok(),
                "disk" => s.disk = v.into(),
                "gpu" => s.gpu = v.into(),
                "net" => s.net = v.replace(' ', " ↑ "),
                "load" => s.load = v.into(),
                "swap" => s.swap = v.replace(' ', " / "),
                "uptime" => s.uptime = v.into(),
                "unit" | "container" | "compose" | "image" if s.services.len() < 200 => {
                    s.services.push(l.into())
                }
                _ => (),
            }
        }
        s
    }
    pub fn summary(&self) -> String {
        let pct = |v: Option<u32>| v.map(|p| format!("{p}%")).unwrap_or("—".into());
        format!("CPU {}    RAM {}", pct(self.cpu), pct(self.ram))
    }
    pub fn alarm(&self, t: u32) -> bool {
        [self.ram, self.cpu].into_iter().flatten().any(|v| v >= t)
    }
}
pub async fn deliver(url: &str, key: &str, event: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://") && !key.is_empty(),
        "HTTPS and signing key required"
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes())?;
    mac.update(event.as_bytes());
    let signature = format!("{:x}", mac.finalize().into_bytes());
    for delay in [0, 2, 8] {
        tokio::time::sleep(Duration::from_secs(delay)).await;
        if client
            .post(url)
            .header("Content-Type", "application/json")
            .header("X-Tero-Signature", &signature)
            .body(event.to_owned())
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return Ok(());
        }
    }
    anyhow::bail!("Webhook delivery failed")
}
#[test]
fn missing() {
    let s = Sample::parse("cpu 0\nunit ssh.service");
    assert_eq!(s.cpu, Some(0));
    assert!(s.ram.is_none());
    assert!(!s.alarm(90));
}
