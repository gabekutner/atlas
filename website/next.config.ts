import type {NextConfig} from "next";

const nextConfig: NextConfig = {
    turbopack: {
        rules: {
            "*.css": {
                loaders: ["@tailwindcss/turbopack"],
                as: "*.css",
            }
        }
    },
    reactStrictMode: true,
    rewrites: async () => [{source: "/api/:path*", destination: `${process.env.ATLAS_SERVER_URL ?? "http://localhost:8080"}/:path*`}],
};

export default nextConfig;
