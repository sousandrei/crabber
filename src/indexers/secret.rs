use super::{Error, Source};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use std::{io::Write, path::Path};

fn key(path: &Path, create: bool) -> Result<LessSafeKey, Error> {
    if create && !path.try_exists().map_err(|_| Error::Key)? {
        let mut bytes = [0; 32];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| Error::Key)?;
        let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or(Error::Key)?)
            .map_err(|_| Error::Key)?;
        file.write_all(&bytes).map_err(|_| Error::Key)?;
        file.as_file().sync_all().map_err(|_| Error::Key)?;
        file.persist_noclobber(path).map_err(|_| Error::Key)?;
    }
    let bytes = std::fs::read(path).map_err(|_| Error::Key)?;
    Ok(LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| Error::Key)?,
    ))
}

pub fn seal(path: &Path, id: &str, source: &Source) -> Result<Vec<u8>, Error> {
    let mut nonce = [0; 12];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| Error::Key)?;
    let mut body = serde_json::to_vec(source).map_err(|_| Error::Key)?;
    key(path, true)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(id.as_bytes()),
            &mut body,
        )
        .map_err(|_| Error::Key)?;
    let mut result = nonce.to_vec();
    result.extend(body);
    Ok(result)
}

pub fn open(path: &Path, id: &str, mut bytes: Vec<u8>) -> Result<Source, Error> {
    let (nonce, body) = bytes.split_at_mut_checked(12).ok_or(Error::Key)?;
    let plaintext = key(path, false)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| Error::Key)?,
            Aad::from(id.as_bytes()),
            body,
        )
        .map_err(|_| Error::Key)?;
    serde_json::from_slice(plaintext).map_err(|_| Error::Key)
}
