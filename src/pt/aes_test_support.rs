use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
pub fn aes_cbc_encrypt_256(key: &[u8], iv: &[u8], pt: &[u8]) -> Vec<u8> {
    let enc = cbc::Encryptor::<aes::Aes256>::new_from_slices(key, iv).unwrap();
    let mut buf = pt.to_vec(); buf.resize(pt.len() + 16, 0);
    let n = enc.encrypt_padded_mut::<Pkcs7>(&mut buf, pt.len()).unwrap().len(); buf.truncate(n); buf
}
pub fn aes_cbc_encrypt_128(key: &[u8], iv: &[u8], pt: &[u8]) -> Vec<u8> {
    let enc = cbc::Encryptor::<aes::Aes128>::new_from_slices(key, iv).unwrap();
    let mut buf = pt.to_vec(); buf.resize(pt.len() + 16, 0);
    let n = enc.encrypt_padded_mut::<Pkcs7>(&mut buf, pt.len()).unwrap().len(); buf.truncate(n); buf
}
