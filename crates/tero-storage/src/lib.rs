use anyhow::{Result, bail, ensure};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, OsRng, rand_core::RngCore},
};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use tero_core::Catalog;
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
use zeroize::Zeroizing;

fn dpapi(input: &[u8], encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let nil = std::ptr::null();
    // DPAPI allocates the result with LocalAlloc. Only this Windows user can unseal it.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &data,
                nil,
                nil.cast(),
                nil.cast_mut().cast(),
                nil.cast(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                std::ptr::null_mut(),
                nil.cast(),
                nil.cast_mut().cast(),
                nil.cast(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let buf = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let v = Zeroizing::new(buf.to_vec());
        buf.fill(0);
        LocalFree(out.pbData.cast());
        Ok(v)
    }
}
pub struct Store(Connection);
#[derive(serde::Serialize, serde::Deserialize)]
pub struct VaultOwner {
    pub url: String,
    pub key: String,
    pub ready: bool,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA secure_delete=ON;PRAGMA cache_size=-512; CREATE TABLE IF NOT EXISTS vault(id INTEGER PRIMARY KEY, payload BLOB NOT NULL);")?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS vault_owners(id TEXT UNIQUE NOT NULL, payload BLOB NOT NULL);")?;
        Ok(Self(db))
    }
    // Kept outside the catalog so an import, reset or sync cannot overwrite admin credentials.
    pub fn vault_owner(&self, id: Option<&str>) -> Result<Option<VaultOwner>> {
        let value:Option<Vec<u8>> = self.0.query_row(
            "SELECT payload FROM vault_owners WHERE ?1 IS NULL OR id=?1 ORDER BY rowid DESC LIMIT 1",
            [id], |r|r.get(0)).optional()?;
        value
            .map(|v| Ok(serde_json::from_slice(&dpapi(&v, false)?)?))
            .transpose()
    }
    pub fn save_vault_owner(&self, id: &str, owner: &VaultOwner) -> Result<()> {
        let raw = Zeroizing::new(serde_json::to_vec(owner)?);
        self.0.execute(
            "INSERT OR REPLACE INTO vault_owners(id,payload) VALUES(?1,?2)",
            rusqlite::params![id, dpapi(&raw, true)?.as_slice()],
        )?;
        Ok(())
    }
    pub fn load(&self) -> Result<Option<Catalog>> {
        let v: Option<Vec<u8>> = self
            .0
            .query_row("SELECT payload FROM vault WHERE id=1", [], |row| row.get(0))
            .optional()?;
        v.map(|b| Ok(serde_json::from_slice(&dpapi(&b, false)?)?))
            .transpose()
    }
    pub fn save(&self, c: &Catalog) -> Result<()> {
        let b = Zeroizing::new(serde_json::to_vec(c)?);
        self.0.execute(
            "INSERT OR REPLACE INTO vault VALUES(1,?1)",
            [dpapi(&b, true)?.as_slice()],
        )?;
        Ok(())
    }
}
fn cipher(p: &str, salt: &[u8]) -> Result<XChaCha20Poly1305> {
    ensure!(!p.is_empty(), "Password required");
    let mut key = Zeroizing::new([0u8; 32]);
    argon2::Argon2::default()
        .hash_password_into(p.as_bytes(), salt, &mut *key)
        .map_err(|_| anyhow::anyhow!("KDF failed"))?;
    Ok(XChaCha20Poly1305::new((&*key).into()))
}
pub fn export(c: &Catalog, p: &str) -> Result<Vec<u8>> {
    let mut b = b"TERO01".to_vec();
    b.resize(46, 0);
    OsRng.fill_bytes(&mut b[6..]);
    let payload = serde_json::to_vec(&c.portable())?;
    let data = cipher(p, &b[6..22])?
        .encrypt(b[22..46].into(), payload.as_slice())
        .map_err(|_| anyhow::anyhow!("Encryption failed"))?;
    b.extend(data);
    Ok(b)
}
pub fn import(b: &[u8], p: &str) -> Result<Catalog> {
    ensure!(
        b.starts_with(b"TERO01") && (62..=16_777_216).contains(&b.len()),
        "Invalid backup"
    );
    let Ok(data) = cipher(p, &b[6..22])?.decrypt(b[22..46].into(), &b[46..]) else {
        bail!("Incorrect password or damaged backup")
    };
    let restored: Catalog = serde_json::from_slice(&data)?;
    for h in &restored.hosts {
        h.validate()?
    }
    Ok(restored.portable())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_catalog_opens_offline_and_stays_separate_from_vault_owner() -> Result<()> {
        let name = format!("file:legacy-{}?mode=memory&cache=shared", OsRng.next_u64());
        let old = Connection::open(&name)?;
        old.execute_batch("CREATE TABLE vault(id INTEGER PRIMARY KEY, payload BLOB NOT NULL)")?;
        let record = br#"{"hosts":[{"id":"local","addr":"127.0.0.1","port":22,"user":"test","group":"Lab"}],"groups":["Lab"]}"#;
        old.execute(
            "INSERT INTO vault VALUES(1,?1)",
            [dpapi(record, true)?.as_slice()],
        )?;
        let db = Store::open(Path::new(&name))?;
        let mut catalog = db.load()?.unwrap();
        assert_eq!(catalog.hosts[0].group, "Lab");
        assert!(catalog.local_platform.is_null());
        assert!(db.vault_owner(None)?.is_none());
        let owner = VaultOwner {
            url: "http://127.0.0.1".into(),
            key: String::new(),
            ready: true,
        };
        db.save_vault_owner("test", &owner)?;
        catalog.hosts[0].name = "Edited offline".into();
        db.save(&catalog)?;
        drop(db);
        let reopened = Store::open(Path::new(&name))?;
        assert_eq!(reopened.load()?.unwrap().hosts[0].name, "Edited offline");
        assert!(reopened.vault_owner(Some("test"))?.unwrap().ready);
        assert!(reopened.vault_owner(Some("other"))?.is_none());
        Ok(())
    }

    #[test]
    fn vault() {
        let db = Store::open(Path::new(":memory:")).unwrap();
        let mut c = Catalog::default();
        c.prefs.signing_key = "test".into();
        db.save(&c).unwrap();
        assert_eq!(db.load().unwrap().unwrap().prefs.signing_key, "test");
        let mut b = export(&c, "test").unwrap();
        assert!(import(&b, "test").unwrap().prefs.signing_key.is_empty());
        b[48] ^= 1;
        assert!(import(&b, "test").is_err());
    }
}
