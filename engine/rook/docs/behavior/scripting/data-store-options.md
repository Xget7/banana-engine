# Data store option objects

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, server and client.

`DataStoreSetOptions`, `DataStoreIncrementOptions` and `DataStoreOptions` work the same on the server and on a client.
Only DataStoreService and the stores themselves are refused on a client.

- `GetMetadata` returns a new table each time, empty until `SetMetadata` is called, and `SetMetadata` copies the table it is given.
- `SetMetadata` and `SetExperimentalFeatures` raise `Argument 1 missing or nil` for nil or nothing, and `Unable to cast string to Dictionary` for a string.
- `SetMetadata` accepts a value of 251 characters and a key of 51 characters, and the new metadata replaces the old.
- `SetExperimentalFeatures` accepts a value that is not a boolean.

All of that is measured.

Creator Hub documents metadata limits of 50 characters a key, 250 a value and 300 in total.
Rook checks them when `SetAsync` or `IncrementAsync` uses the options, and raises its own `AttributeSizeTooLarge` or `AttributeFormatError` text there.
Where Studio checks them, and with which text, is Inference: the probe made no data store request.
