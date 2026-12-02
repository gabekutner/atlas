The `atlas-bucket` crate reads files from a private storage bucket. It speaks Amazon's S3 protocol, which most storage providers also accept, so the same code works with Cloudflare R2, Amazon S3, Backblaze B2 and others.

The bucket stays private. Every request is signed with the bucket's keys. The secret is never sent, only a signature worked out from it and the request's details, which the provider works out too and compares. A request without the right signature gets nothing.

It's kept to what the server needs, which is reading a small file and downloading a large one to disk. A file the bucket doesn't have comes back as its own error, so a missing tile can be told from a failed connection.
