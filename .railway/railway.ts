import { defineRailway, github, postgres, preserve, project, redis, service, volume } from "railway/iac";

export default defineRailway(() => {
  const Postgres = postgres("Postgres", { region: "us-west2" });
  Postgres.deploy = { multiRegionConfig: { "us-west2": { numReplicas: 1 } } };
  Postgres.networking = { privateNetworkEndpoint: "postgres" };
  const Redis = redis("Redis", { region: "us-west2" });
  Redis.deploy = { multiRegionConfig: { "us-west2": { numReplicas: 1 } }, startCommand: "/bin/sh -c \"rm -rf $RAILWAY_VOLUME_MOUNT_PATH/lost+found/ && exec docker-entrypoint.sh redis-server --requirepass $REDIS_PASSWORD --save 60 1 --dir $RAILWAY_VOLUME_MOUNT_PATH\"" };
  Redis.networking = { privateNetworkEndpoint: "redis" };
  const postgresVolume = volume("postgres-volume", { alerts: { usage: { "100": {}, "80": {}, "95": {} } }, allowOnlineResize: true, region: "us-west2", sizeMB: 50000 });
  const redisVolume = volume("redis-volume", { alerts: { usage: { "100": {}, "80": {}, "95": {} } }, allowOnlineResize: true, region: "us-west2", sizeMB: 50000 });
  const atlas = service("atlas", {
    source: github("gabekutner/atlas", { branch: "master", commitSha: "8b2613562d31fc46a7f07d8e199fc93d6005c307", upstreamUrl: "https://github.com/gabekutner/atlas" }),
    build: { buildEnvironment: "V3", builder: "RAILPACK" },
    healthcheck: "/health",
    replicas: { "us-west2": 1 },
    env: { ATLAS_BUCKET_ENDPOINT: preserve(), ATLAS_BUCKET_KEY: preserve(), ATLAS_BUCKET_SECRET: preserve(), ATLAS_DATABASE: preserve(), ATLAS_REDIS: preserve(), ATLAS_TILES: preserve(), PORT: preserve() },
  });

  return project("gracious-perception", {
    variables: { managed: true },
    resources: [Postgres, Redis, atlas, postgresVolume, redisVolume],
  });
});
