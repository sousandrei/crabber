#[derive(Debug, thiserror::Error)]
#[error("cannot read or protect stored credentials")]
pub(crate) struct Error;
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use std::{io::Write, path::Path};

fn key(path: &Path, create: bool) -> Result<LessSafeKey, Error> {
    if create && !path.try_exists().map_err(|_| Error)? {
        let mut bytes = [0; 32];
        SystemRandom::new().fill(&mut bytes).map_err(|_| Error)?;
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().ok_or(Error)?).map_err(|_| Error)?;
        file.write_all(&bytes).map_err(|_| Error)?;
        file.as_file().sync_all().map_err(|_| Error)?;
        file.persist_noclobber(path).map_err(|_| Error)?;
    }
    let bytes = std::fs::read(path).map_err(|_| Error)?;
    Ok(LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| Error)?,
    ))
}

pub fn seal(path: &Path, id: &str, source: &impl serde::Serialize) -> Result<Vec<u8>, Error> {
    let mut nonce = [0; 12];
    SystemRandom::new().fill(&mut nonce).map_err(|_| Error)?;
    let mut body = serde_json::to_vec(source).map_err(|_| Error)?;
    key(path, true)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(id.as_bytes()),
            &mut body,
        )
        .map_err(|_| Error)?;
    let mut result = nonce.to_vec();
    result.extend(body);
    Ok(result)
}

pub fn open<T: serde::de::DeserializeOwned>(
    path: &Path,
    id: &str,
    mut bytes: Vec<u8>,
) -> Result<T, Error> {
    let (nonce, body) = bytes.split_at_mut_checked(12).ok_or(Error)?;
    let plaintext = key(path, false)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| Error)?,
            Aad::from(id.as_bytes()),
            body,
        )
        .map_err(|_| Error)?;
    serde_json::from_slice(plaintext).map_err(|_| Error)
}
