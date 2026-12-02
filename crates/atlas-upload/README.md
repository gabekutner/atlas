The `atlas-upload` crate sends a folder of tiles the `atlas-builder` crate made up to a private bucket, where `atlas-server` can open them from anywhere.

Each build goes in a folder of its own in the bucket, and several files are sent at once. The bucket's pointer to the latest build moves only once every file of the new one is in, so a server opening the bucket in the middle of an upload still gets the whole previous build, never half of the new one. Older builds stay where they are until you remove them.

The bucket's address and keys come from the same settings `atlas-server` reads. From the root of the repository:

```bash
ATLAS_BUCKET_ENDPOINT=https://<account>.r2.cloudflarestorage.com ATLAS_BUCKET_KEY=<id> ATLAS_BUCKET_SECRET=<secret> cargo run --release -p atlas-upload -- data/SanFrancisco s3://<bucket>
```

Only the road files are sent. The `cells` and `places` folders stay behind, since nothing reads them from a bucket.
