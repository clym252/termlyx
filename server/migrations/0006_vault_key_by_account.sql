-- Format v2: the vault key wrapped under the account secret (73 bytes, opaque
-- to the server). NULL for a v1 account until a device uploads it.
ALTER TABLE accounts ADD COLUMN vault_key_by_account BLOB;
