The `atlas-upload` crate sends a folder of tiles the `atlas-builder` crate made up to a private bucket, where `atlas-server` can open them from anywhere.

Each build goes in a folder of its own in the bucket, and several files are sent at once. The bucket's pointer to the latest build moves only once every file of the new one is in, so a server opening the bucket in the middle of an upload still gets the whole previous build, never half of the new one. Older builds stay where they are until you remove them.

The bucket's address and keys come from the same settings `atlas-server` reads. From the root of the repository:

```bash
ATLAS_BUCKET_ENDPOINT=https://<account>.r2.cloudflarestorage.com ATLAS_BUCKET_KEY=<id> ATLAS_BUCKET_SECRET=<secret> cargo run --release -p atlas-upload -- data/SanFrancisco s3://<bucket>
```

Only the road files are sent. The `cells` and `places` folders stay behind, since nothing reads them from a bucket.


### Updating the tiles

When the map data has changed, build the new extract with `atlas-builder`, upload it the same way, and restart `atlas-server`. Every build gets a number of its own from the clock, so the upload lands beside the last one, and a server already running carries on with the build it started on until it's restarted. A device that was being tracked on the old build starts afresh on the new one. Once no server is on the old build, its folder can be deleted from the bucket.

When the format of the tiles has changed, a server from before the change can't read the new tiles and a server from after it can't read the old ones. Upload the new tiles to a folder of their own, such as `s3://<bucket>/v2`, and start the new server on that folder. The old server keeps reading the old folder until it's replaced, and then the old folder can be deleted.
