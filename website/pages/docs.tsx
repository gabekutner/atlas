import Head from "next/head";
import CONST from "@website/CONST";
import InlineCode from "@components/InlineCode";
import Parameter from "@components/Parameter";
import TextLink from "@components/TextLink";
import SplitLayout from "@components/SplitLayout";
import CodeSection from "@components/CodeSection";
import type CodeSectionProps from "@components/CodeSection/types";
import WebsiteHeader from "@components/WebsiteHeader";
import NavigationSidebar from "@components/Navigation/NavigationSidebar";
import type {NavigationMenuItemGroupProps} from "@components/Navigation/NavigationSidebar/types";

const menuItems: NavigationMenuItemGroupProps[] = [
    {
        title: "Getting started",
        items: [
            {href: "#introduction", label: "Introduction"},
            {href: "#quick-start", label: "Quick start"},
            {href: "#authentication", label: "Authentication"},
            {href: "#errors", label: "Errors"},
        ],
    },
    {
        title: "Endpoints",
        items: [
            {href: "#report-a-location", label: "Report a location", verb: CONST.HTTP_VERBS.POST},
            {href: "#report-a-batch-of-locations", label: "Report a batch", verb: CONST.HTTP_VERBS.POST},
            {href: "#retrieve-a-device", label: "Retrieve a device", verb: CONST.HTTP_VERBS.GET},
            {href: "#forget-a-device", label: "Forget a device", verb: CONST.HTTP_VERBS.DEL},
            {href: "#subscribe", label: "Subscribe", verb: CONST.HTTP_VERBS.WS},
        ],
    },
        {
        title: "SDK",
        items: [
            {href: "#react-native", label: "React Native"},
        ],
    },
];

const projectSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `ATLAS_PROJECT_ID=prj_3f9a1c0b7d2e4a68
ATLAS_API_KEY=atlas_4f9c...
ATLAS_SECRET_KEY=9b1d...`,
};

const reportLocationSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl -X POST ${CONST.API_URL}/devices/driver-123/locations \\
  -H "Authorization: Bearer $ATLAS_API_KEY" \\
  -d '{"latitude": 37.740479, "longitude": -122.465182, "accuracy": 8}'`,
    [CONST.CODE_LANGUAGES.RUBY]: `require "net/http"
require "json"

uri = URI("${CONST.API_URL}/devices/driver-123/locations")
headers = {"Authorization" => "Bearer #{ENV["ATLAS_API_KEY"]}"}
location = {latitude: 37.740479, longitude: -122.465182, accuracy: 8}

response = Net::HTTP.post(uri, location.to_json, headers)`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import httpx

url = "${CONST.API_URL}/devices/driver-123/locations"
headers = {"Authorization": f"Bearer {os.environ['ATLAS_API_KEY']}"}
location = {"latitude": 37.740479, "longitude": -122.465182, "accuracy": 8}

response = httpx.post(url, headers=headers, json=location)`,
    [CONST.CODE_LANGUAGES.NODE]: `const location = {latitude: 37.740479, longitude: -122.465182, accuracy: 8};

const response = await fetch("${CONST.API_URL}/devices/driver-123/locations", {
    method: "POST",
    headers: {Authorization: \`Bearer \${process.env.ATLAS_API_KEY}\`},
    body: JSON.stringify(location),
});`,
};

const tokenSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.RUBY]: `require "jwt"

claims = {iss: ENV["ATLAS_PROJECT_ID"], devices: ["driver-123"], exp: Time.now.to_i + 3600}

token = JWT.encode(claims, ENV["ATLAS_SECRET_KEY"], "HS256")`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import time
import jwt

claims = {"iss": os.environ["ATLAS_PROJECT_ID"], "devices": ["driver-123"], "exp": int(time.time()) + 3600}

token = jwt.encode(claims, os.environ["ATLAS_SECRET_KEY"], algorithm="HS256")`,
    [CONST.CODE_LANGUAGES.NODE]: `import jwt from "jsonwebtoken";

const claims = {iss: process.env.ATLAS_PROJECT_ID, devices: ["driver-123"]};

const token = jwt.sign(claims, process.env.ATLAS_SECRET_KEY, {algorithm: "HS256", expiresIn: "1h"});`,
};

const installSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `npm install @gabekutner/react-native-atlas`,
};

const connectSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.REACT_NATIVE]: `import ReactNativeAtlas from "@gabekutner/react-native-atlas";

function fetchAuthorizationToken(devices: string[]) {
    return fetch(\`https://your-backend.example.com/atlas-token?devices=\${devices.join(",")}\`)
        .then((response) => response.text());
}

ReactNativeAtlas.ready({
    url: "${CONST.API_URL.replace("https", "wss")}/subscribe",  
    authorization: {fetchAuthorizationToken}
}).then(ReactNativeAtlas.connect);`,
};

const markerSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.REACT_NATIVE]: `import type {MarkerFrame} from "@gabekutner/react-native-atlas";
import {useMarker} from "@gabekutner/react-native-atlas";

function UserMarker() {
    const marker: MarkerFrame | null = useMarker("driver-123");

    if (!marker) {
        return null;
    }

    // Render your marker here.
}`,
};

const reportLocationRequestSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl -X POST ${CONST.API_URL}/devices/driver-123/locations \\
  -H "Authorization: Bearer $ATLAS_API_KEY" \\
  -d '{"latitude": 37.740479, "longitude": -122.465182, "accuracy": 8, "at": "2026-12-04T02:49:52Z", "speed": 8.2, "speedAccuracy": 1.5, "heading": 194.8, "headingAccuracy": 10}'`,
    [CONST.CODE_LANGUAGES.RUBY]: `require "net/http"
require "json"

response = Net::HTTP.post(
  URI("${CONST.API_URL}/devices/driver-123/locations"),
  {
    latitude: 37.740479,
    longitude: -122.465182,
    accuracy: 8,
    at: "2026-12-04T02:49:52Z",
    speed: 8.2,
    speedAccuracy: 1.5,
    heading: 194.8,
    headingAccuracy: 10,
  }.to_json,
  {"Authorization" => "Bearer #{ENV["ATLAS_API_KEY"]}"}
)`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import httpx

response = httpx.post(
    url="${CONST.API_URL}/devices/driver-123/locations",
    headers={"Authorization": f"Bearer {os.environ['ATLAS_API_KEY']}"},
    json={
        "latitude": 37.740479,
        "longitude": -122.465182,
        "accuracy": 8,
        "at": "2026-12-04T02:49:52Z",
        "speed": 8.2,
        "speedAccuracy": 1.5,
        "heading": 194.8,
        "headingAccuracy": 10,
    }
)`,
    [CONST.CODE_LANGUAGES.NODE]: `const response = await fetch("${CONST.API_URL}/devices/driver-123/locations", {
    method: "POST",
    headers: {Authorization: \`Bearer \${process.env.ATLAS_API_KEY}\`},
    body: JSON.stringify({
        latitude: 37.740479,
        longitude: -122.465182,
        accuracy: 8,
        at: "2026-12-04T02:49:52Z",
        speed: 8.2,
        speedAccuracy: 1.5,
        heading: 194.8,
        headingAccuracy: 10,
    }),
});`,
};

const reportLocationResponseSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "update",
    "device": "driver-123",
    "tracked": {
        "now": {
            "at": "2026-12-04T02:49:52.441Z",
            "point": {
                "latitude": 37.740321, 
                "longitude": -122.465291
            },
            "speed": 1.9,
            "heading": 209.1,
            "uncertainty": 8.0
        },
        "matched": {
            "at": "2026-12-04T02:49:52.441Z",
            "position": {
                "latitude": 37.740296, 
                "longitude": -122.465174
            },
            "road": {
                "name": "Claremont Boulevard", 
                "class": "tertiary", 
                "speedLimit": 12.5
            },
            "heading": 194.8,
            "path": [
                {
                    "latitude": 37.740463, 
                    "longitude": -122.465116
                }, 
                {
                    "latitude": 37.740296, 
                    "longitude": -122.465174
                }
            ],
            "jump": false,
            "ahead": [
                {
                    "latitude": 37.740296, 
                    "longitude": -122.465174
                }, 
                {
                    "latitude": 37.740207, 
                    "longitude": -122.465204
                }
            ],
            "clear": 10.3
        }
    }
}`,
};

const reportBatchRequestSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl -X POST ${CONST.API_URL}/devices/driver-123/locations/batch \\
  -H "Authorization: Bearer $ATLAS_API_KEY" \\
  -d '{"locations": [{"latitude": 37.740479, "longitude": -122.465182, "accuracy": 8, "at": "2026-12-04T02:49:50Z"}, {"latitude": 37.740321, "longitude": -122.465291, "accuracy": 8, "at": "2026-12-04T02:49:52Z"}]}'`,
    [CONST.CODE_LANGUAGES.RUBY]: `require "net/http"
require "json"

response = Net::HTTP.post(
  URI("${CONST.API_URL}/devices/driver-123/locations/batch"),
  {
    locations: [
      {latitude: 37.740479, longitude: -122.465182, accuracy: 8, at: "2026-12-04T02:49:50Z"},
      {latitude: 37.740321, longitude: -122.465291, accuracy: 8, at: "2026-12-04T02:49:52Z"},
    ],
  }.to_json,
  {"Authorization" => "Bearer #{ENV["ATLAS_API_KEY"]}"}
)`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import httpx

response = httpx.post(
    url="${CONST.API_URL}/devices/driver-123/locations/batch",
    headers={"Authorization": f"Bearer {os.environ['ATLAS_API_KEY']}"},
    json={
        "locations": [
            {"latitude": 37.740479, "longitude": -122.465182, "accuracy": 8, "at": "2026-12-04T02:49:50Z"},
            {"latitude": 37.740321, "longitude": -122.465291, "accuracy": 8, "at": "2026-12-04T02:49:52Z"},
        ],
    }
)`,
    [CONST.CODE_LANGUAGES.NODE]: `const response = await fetch("${CONST.API_URL}/devices/driver-123/locations/batch", {
    method: "POST",
    headers: {Authorization: \`Bearer \${process.env.ATLAS_API_KEY}\`},
    body: JSON.stringify({
        locations: [
            {latitude: 37.740479, longitude: -122.465182, accuracy: 8, at: "2026-12-04T02:49:50Z"},
            {latitude: 37.740321, longitude: -122.465291, accuracy: 8, at: "2026-12-04T02:49:52Z"},
        ],
    }),
});`,
};

const retrieveDeviceRequestSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl ${CONST.API_URL}/devices/driver-123 \\
  -H "Authorization: Bearer $ATLAS_API_KEY"`,
    [CONST.CODE_LANGUAGES.RUBY]: `require "net/http"

response = Net::HTTP.get(
  URI("${CONST.API_URL}/devices/driver-123"),
  {"Authorization" => "Bearer #{ENV["ATLAS_API_KEY"]}"}
)`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import httpx

response = httpx.get(
    url="${CONST.API_URL}/devices/driver-123",
    headers={"Authorization": f"Bearer {os.environ['ATLAS_API_KEY']}"}
)`,
    [CONST.CODE_LANGUAGES.NODE]: `const response = await fetch("${CONST.API_URL}/devices/driver-123", {
    method: "GET",
    headers: {Authorization: \`Bearer \${process.env.ATLAS_API_KEY}\`},
});`,
};

const forgetDeviceRequestSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl -X DELETE ${CONST.API_URL}/devices/driver-123 \\
  -H "Authorization: Bearer $ATLAS_API_KEY"`,
    [CONST.CODE_LANGUAGES.RUBY]: `require "net/http"

uri = URI("${CONST.API_URL}/devices/driver-123")

response = Net::HTTP.start(uri.host, uri.port, use_ssl: true) do |http|
  http.delete(uri.path, {"Authorization" => "Bearer #{ENV["ATLAS_API_KEY"]}"})
end`,
    [CONST.CODE_LANGUAGES.PYTHON]: `import os
import httpx

response = httpx.delete(
    url="${CONST.API_URL}/devices/driver-123",
    headers={"Authorization": f"Bearer {os.environ['ATLAS_API_KEY']}"}
)`,
    [CONST.CODE_LANGUAGES.NODE]: `const response = await fetch("${CONST.API_URL}/devices/driver-123", {
    method: "DELETE",
    headers: {Authorization: \`Bearer \${process.env.ATLAS_API_KEY}\`},
});`,
};

const forgetDeviceResponseSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "forgotten",
    "device": "driver-123"
}`,
};

const subscribeSendSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "authorize",
    "token": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9..."
}

{
    "type": "subscribe",
    "devices": ["driver-123"]
}`,
};

const subscribeReceiveSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "authorized",
    "expires": "2026-12-04T03:49:52Z"
}

{
    "type": "update",
    "device": "driver-123",
    "tracked": {
        "now": {
            "at": "2026-12-04T02:49:52.441Z",
            "point": {
                "latitude": 37.740321,
                "longitude": -122.465291
            },
            "speed": 1.9,
            "heading": 209.1,
            "uncertainty": 8.0
        }
    }
}

{
    "type": "heartbeat"
}`,
};

const authenticatedRequestSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.CURL]: `curl ${CONST.API_URL}/devices/driver-123 \\
  -H "Authorization: Bearer $ATLAS_API_KEY"`,
};

const errorResponseSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "error",
    "code": "invalid_api_key",
    "message": "The API key isn't valid."
}`,
};

const rejectedResponseSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.NODE]: `{
    "type": "rejected",
    "device": "driver-123",
    "reason": "out_of_order"
}`,
};

const listenerSnippets: CodeSectionProps["snippets"] = {
    [CONST.CODE_LANGUAGES.REACT_NATIVE]: `import ReactNativeAtlas from "@gabekutner/react-native-atlas";

const subscription = ReactNativeAtlas.onUpdate((update) => {
    console.log(update.device, update.tracked.now.point);
});

subscription.remove();`,
};

function DocsPage() {
    return (
        <>
            <Head>
                <title>Atlas API Reference</title>
            </Head>
            <WebsiteHeader />
            <div className="flex">
                <NavigationSidebar menuItems={menuItems} />
                <main className="min-w-0 flex-1">
                    <SplitLayout
                        id="introduction"
                        rightContent={
                            <div className="mt-10">
                                <CodeSection title="BASE URL" snippets={{[CONST.CODE_LANGUAGES.CURL]: CONST.API_URL}} />
                            </div>
                        }
                    >
                        <h1 className="mb-3.5 text-[28px] font-semibold tracking-tight text-ink">API Reference</h1>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            The Atlas API is a <TextLink href="https://en.wikipedia.org/wiki/REST">REST</TextLink> API. Requests and responses are <TextLink href="https://en.wikipedia.org/wiki/JSON">JSON</TextLink>, and it uses standard <TextLink href="https://en.wikipedia.org/wiki/HTTP#Request_methods">HTTP verbs</TextLink> and <TextLink href="https://en.wikipedia.org/wiki/List_of_HTTP_status_codes">status codes</TextLink>. Live updates are delivered over <TextLink href="https://en.wikipedia.org/wiki/WebSocket">WebSocket</TextLink>.
                        </p>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            Every request belongs to a project, identified by the API key it carries. Devices in one project are never visible to another, so a second project works as a test environment.
                        </p>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            There is nothing to set up before the first request. A device exists from the first location you report for it, under whatever device ID you choose, and is forgotten after ten minutes without a report.
                        </p>
                        <p className="max-w-[560px] text-[15px] leading-relaxed">
                            Locations can be reported one at a time or in a <TextLink href="#report-a-batch-of-locations">batch</TextLink>. A location recorded more than two minutes before it is reported is rejected, so a backlog older than that is not worth sending.
                        </p>
                    </SplitLayout>
                    <section id="quick-start" className="scroll-mt-[60px] border-b border-line py-11 pr-10 pl-12">
                        <div className="max-w-[680px] text-[15px] leading-relaxed">
                            <h2 className="mb-3 text-[21px] font-semibold tracking-tight text-ink">Quick start</h2>
                            <p className="mb-3">This quick start guide will show you how to create a project, report streamed locations, authenticate your app to watch streamed locations, and render a smoothly moving marker.</p>
                            <p className="mb-8">This guide uses the term <b>device ID</b> for the ID of whatever you are tracking. In your system that may be a user ID, an account ID, etc. They all mean the same thing here, and this guide calls it a device ID throughout since we are tracking devices. A device ID can be up to 128 bytes long.</p>
                            <h3 id="create-a-project" className="mb-2 scroll-mt-[60px] text-base font-semibold text-ink">1. Create a project and save credentials</h3>
                            <p className="mb-4">Before writing any code, you'll need three variables in your backend's environment. <InlineCode>ATLAS_API_KEY</InlineCode> authenticates the HTTP requests your backend makes. <InlineCode>ATLAS_PROJECT_ID</InlineCode> and <InlineCode>ATLAS_SECRET_KEY</InlineCode> are used to create the <TextLink href="https://en.wikipedia.org/wiki/JSON_Web_Token">JWTs</TextLink> you'll issue so your app can connect to the <TextLink href="https://en.wikipedia.org/wiki/WebSocket">WebSocket</TextLink>. To get these environment variables, <TextLink href="#">set up a project</TextLink>.</p>
                            <CodeSection title=".env" snippets={projectSnippets} />
                            <h3 id="report-locations" className="mt-10 mb-2 scroll-mt-[60px] text-base font-semibold text-ink">2. Report locations</h3>
                            <p className="mb-4">Each time your backend receives a new location update, report that update to Atlas with a <InlineCode>POST</InlineCode> request. Include the <InlineCode>ATLAS_API_KEY</InlineCode> you got from the <TextLink href="#create-a-project">create a project section</TextLink> as a <TextLink href="https://datatracker.ietf.org/doc/html/rfc6750">Bearer Token</TextLink>. The URL contains the device ID. There is no step to register a device ID, the first location you report for it is what creates the device.</p>
                            <CodeSection snippets={reportLocationSnippets} />
                            <h3 id="authenticate-your-app" className="mt-10 mb-2 scroll-mt-[60px] text-base font-semibold text-ink">3. Authenticate your app</h3>
                            <p className="mb-3">Now that locations are being reported to Atlas, you need to set up how your app watches those location updates.</p>
                            <p className="mb-4">That connection is made over <TextLink href="https://en.wikipedia.org/wiki/WebSocket">WebSocket</TextLink>, and to ensure that not just anyone can watch live location streams it needs a <TextLink href="https://en.wikipedia.org/wiki/JSON_Web_Token">JWT</TextLink> to connect. On your backend, create an endpoint that issues the JWT. This lists which device IDs your app is allowed to watch. Sign the JWT with the <InlineCode>ATLAS_SECRET_KEY</InlineCode>, and set its issuer to <InlineCode>ATLAS_PROJECT_ID</InlineCode>, and set an expiry of one hour or less.</p>
                            <CodeSection snippets={tokenSnippets} />
                            <h3 id="render-the-marker" className="mt-10 mb-2 scroll-mt-[60px] text-base font-semibold text-ink">4. Render the marker</h3>
                            <p className="mb-4">Install the <InlineCode>@gabekutner/react-native-atlas</InlineCode> SDK in your app. Give it a function that makes the API request to your endpoint you just created in the <TextLink href="#authenticate-your-app">authenticate your app section</TextLink>. Then, wherever you need a device's location, call <InlineCode>useMarker</InlineCode> with its device ID. It returns the device's <InlineCode>position</InlineCode> and <InlineCode>heading</InlineCode>, updated on every frame.</p>
                            <div className="flex flex-col gap-4">
                                <CodeSection title="TERMINAL" snippets={installSnippets} />
                                <p>Wherever your app starts, call <InlineCode>ready()</InlineCode> to configure the SDK. Include the <InlineCode>connect()</InlineCode> call to connect to the <TextLink href="https://en.wikipedia.org/wiki/WebSocket">WebSocket</TextLink> and receive location updates.</p>
                                <CodeSection snippets={connectSnippets} />
                                <CodeSection snippets={markerSnippets} />
                            </div>
                        </div>
                    </section>
                    <SplitLayout id="authentication" rightContent={<CodeSection title="AUTHENTICATED REQUEST" snippets={authenticatedRequestSnippets} />}>
                        <h2 className="mb-3 text-[21px] font-semibold tracking-tight text-ink">Authentication</h2>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            The Atlas API uses your <InlineCode>ATLAS_API_KEY</InlineCode> to authenticate HTTP requests. Send it as a <TextLink href="https://datatracker.ietf.org/doc/html/rfc6750">Bearer Token</TextLink> in the <InlineCode>Authorization</InlineCode> header of every request. A request without a valid API key fails with a <InlineCode>401</InlineCode>.
                        </p>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            The WebSocket does not use the API key. Your app authorizes with a <TextLink href="https://en.wikipedia.org/wiki/JSON_Web_Token">JWT</TextLink> that your backend issues, as described in <TextLink href="#subscribe">Subscribe</TextLink>.
                        </p>
                        <p className="max-w-[560px] text-[15px] leading-relaxed">
                            Your <InlineCode>ATLAS_API_KEY</InlineCode> and <InlineCode>ATLAS_SECRET_KEY</InlineCode> belong in your backend's environment. Never put them in your app or commit them to a repository.
                        </p>
                    </SplitLayout>
                    <SplitLayout
                        id="errors"
                        rightContent={
                            <>
                                <CodeSection title="ERROR" snippets={errorResponseSnippets} />
                                <CodeSection title="REJECTED LOCATION" snippets={rejectedResponseSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-3 text-[21px] font-semibold tracking-tight text-ink">Errors</h2>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            Atlas uses standard <TextLink href="https://en.wikipedia.org/wiki/List_of_HTTP_status_codes">HTTP status codes</TextLink>. A failed request returns a message with the type <InlineCode>error</InlineCode>, a <InlineCode>code</InlineCode> that identifies the error, and a <InlineCode>message</InlineCode> that says what went wrong. Write your code against the <InlineCode>code</InlineCode>, as the wording of the <InlineCode>message</InlineCode> can change.
                        </p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">
                            A rejected location is not an error. When a location can't be used, <TextLink href="#report-a-location">Report a location</TextLink> returns a <InlineCode>200</InlineCode> with the type <InlineCode>rejected</InlineCode> and a <InlineCode>reason</InlineCode>. Nothing is sent to apps watching this device ID.
                        </p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Error codes</h3>
                        <Parameter name="invalid_body" type="400">
                            The request body can't be read, a required parameter is missing, or a batch has no locations.
                        </Parameter>
                        <Parameter name="invalid_time" type="400">
                            The <InlineCode>at</InlineCode> parameter is not an RFC 3339 time.
                        </Parameter>
                        <Parameter name="invalid_device_id" type="400">
                            The device ID is empty, longer than 128 bytes, or can't be read.
                        </Parameter>
                        <Parameter name="missing_api_key" type="401">
                            The request has no API key.
                        </Parameter>
                        <Parameter name="invalid_api_key" type="401">
                            The API key isn't valid.
                        </Parameter>
                        <Parameter name="device_not_found" type="404">
                            There is no recent location for this device ID.
                        </Parameter>
                        <Parameter name="not_found" type="404">
                            There is no endpoint at this path.
                        </Parameter>
                        <Parameter name="method_not_allowed" type="405">
                            The endpoint doesn't accept this HTTP verb.
                        </Parameter>
                        <Parameter name="body_too_large" type="413">
                            The request body is larger than 4 kilobytes, or 64 kilobytes for a batch.
                        </Parameter>
                        <Parameter name="upgrade_required" type="426">
                            The request to <TextLink href="#subscribe">Subscribe</TextLink> was not a WebSocket connection.
                        </Parameter>
                        <Parameter name="internal_error" type="500">
                            Something went wrong on Atlas's end.
                        </Parameter>
                        <Parameter name="busy" type="503">
                            Too many locations arrived for this device ID at once. Send the request again.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Rejection reasons</h3>
                        <Parameter name="out_of_order" type="string">
                            The location was recorded before the last one accepted for this device ID.
                        </Parameter>
                        <Parameter name="duplicate" type="string">
                            The location has the same <InlineCode>at</InlineCode> as the last one accepted for this device ID.
                        </Parameter>
                        <Parameter name="stale" type="string">
                            The location was recorded more than two minutes before it was reported.
                        </Parameter>
                        <Parameter name="recorded_in_future" type="string">
                            The location's <InlineCode>at</InlineCode> is more than ten seconds in the future.
                        </Parameter>
                        <Parameter name="accuracy_missing" type="string">
                            The location's <InlineCode>accuracy</InlineCode> is zero or below.
                        </Parameter>
                        <Parameter name="accuracy_too_poor" type="string">
                            The location's <InlineCode>accuracy</InlineCode> is above 100 meters.
                        </Parameter>
                        <Parameter name="impossible_jump" type="string">
                            The device would have had to travel faster than 70 meters per second to reach this location. After three of these in a row, Atlas accepts the location and starts over from it.
                        </Parameter>
                        <Parameter name="coordinates_out_of_range" type="string">
                            The latitude is outside -90 to 90, or the longitude is outside -180 to 180.
                        </Parameter>
                        <Parameter name="null_island" type="string">
                            The latitude and longitude are both zero.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">WebSocket error codes</h3>
                        <Parameter name="invalid_message" type="error">
                            The message isn't valid JSON.
                        </Parameter>
                        <Parameter name="unknown_message_type" type="error">
                            The message's <InlineCode>type</InlineCode> isn't one Atlas knows.
                        </Parameter>
                        <Parameter name="devices_not_allowed" type="error">
                            The JWT doesn't list some of the device IDs. They are returned in <InlineCode>devices</InlineCode>.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">WebSocket close codes</h3>
                        <Parameter name="4001" type="Unauthorized">
                            The JWT is invalid, expired, or lasts longer than one hour, or your app didn't authorize within 10 seconds.
                        </Parameter>
                        <Parameter name="4002" type="Behind">
                            Your app is reading updates too slowly to keep up. Connect again.
                        </Parameter>
                        <Parameter name="1001" type="Going Away">
                            The server is restarting. Connect again.
                        </Parameter>
                        <Parameter name="1011" type="Internal Error">
                            Something went wrong on Atlas's end. Connect again.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="report-a-location"
                        rightContent={
                            <>
                                <CodeSection snippets={reportLocationRequestSnippets} />
                                <CodeSection title="RESPONSE" snippets={reportLocationResponseSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-2 text-[21px] font-semibold tracking-tight text-ink">Report a location</h2>
                        <p className="mb-4 font-mono text-[13px] text-ink">
                            <span className={`mr-2 font-semibold ${CONST.HTTP_VERBS.COLORS.POST}`}>POST</span>
                            <InlineCode>{"/devices/{id}/locations"}</InlineCode>
                        </p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">Report one location update for a device. Atlas cleans the update, smooths it, and matches it to a road. The response the caller receives is also received by any other apps watching this device ID over the WebSocket.</p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Path parameters</h3>
                        <Parameter name="id" type="string" isRequired>
                            The unique identifier you assign for this device. Can be no longer than 128 bytes.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Body parameters</h3>
                        <Parameter name="latitude" type="number" isRequired>
                            The latitude of the latest update, in degrees.
                        </Parameter>
                        <Parameter name="longitude" type="number" isRequired>
                            The longitude of the latest update, in degrees.
                        </Parameter>
                        <Parameter name="accuracy" type="number" isRequired>
                            The radius of horizontal accuracy, in meters. Must be above zero.
                        </Parameter>
                        <Parameter name="at" type="string">
                            When the location was recorded, as an RFC 3339 time. Defaults to the time the request arrives.
                        </Parameter>
                        <Parameter name="speed" type="number">
                            The speed of the device at the time of the latest update, in meters per second.
                        </Parameter>
                        <Parameter name="speedAccuracy" type="number">
                            The accuracy of the speed of the device at the time of the latest update, in meters per second.
                        </Parameter>
                        <Parameter name="heading" type="number">
                            The orientation of the device at the time of the latest update, in degrees clockwise from north.
                        </Parameter>
                        <Parameter name="headingAccuracy" type="number">
                            The accuracy of the orientation of the device at the time of the latest update, in degrees.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Response attributes</h3>
                        <Parameter name="type" type="string">
                            Always <InlineCode>update</InlineCode> for a location that was accepted.
                        </Parameter>
                        <Parameter name="device" type="string">
                            The unique identifier you assign for this device.
                        </Parameter>
                        <Parameter name="tracked.now" type="object">
                            The location of the device after Atlas cleans and smooths the update, before it is matched to a road. Always present.
                        </Parameter>
                        <Parameter name="tracked.now.at" type="string">
                            When the device was at this location, as an RFC 3339 time.
                        </Parameter>
                        <Parameter name="tracked.now.point" type="object">
                            The <InlineCode>latitude</InlineCode> and <InlineCode>longitude</InlineCode> of the device, in degrees.
                        </Parameter>
                        <Parameter name="tracked.now.speed" type="number">
                            The speed of the device, in meters per second.
                        </Parameter>
                        <Parameter name="tracked.now.heading" type="number">
                            The direction the device is moving, in degrees clockwise from north. Not present when the device is moving too slowly to tell.
                        </Parameter>
                        <Parameter name="tracked.now.uncertainty" type="number">
                            How far the <InlineCode>point</InlineCode> may be from the device's true location, in meters.
                        </Parameter>
                        <Parameter name="tracked.matched" type="object">
                            The location of the device on the road. Not present until Atlas has settled on a road for the device, while the device is off the road, or when the device is outside the area Atlas has roads for.
                        </Parameter>
                        <Parameter name="tracked.matched.at" type="string">
                            When the device was at this position, as an RFC 3339 time.
                        </Parameter>
                        <Parameter name="tracked.matched.position" type="object">
                            The <InlineCode>latitude</InlineCode> and <InlineCode>longitude</InlineCode> of the device on the road, in degrees.
                        </Parameter>
                        <Parameter name="tracked.matched.road.name" type="string">
                            The name of the road the device is on.
                        </Parameter>
                        <Parameter name="tracked.matched.road.class" type="string">
                            The kind of road. One of <InlineCode>motorway</InlineCode>, <InlineCode>trunk</InlineCode>, <InlineCode>primary</InlineCode>, <InlineCode>secondary</InlineCode>, <InlineCode>tertiary</InlineCode>, <InlineCode>unclassified</InlineCode>, <InlineCode>residential</InlineCode>, <InlineCode>living street</InlineCode>, <InlineCode>service</InlineCode>, <InlineCode>pedestrian</InlineCode>, <InlineCode>footway</InlineCode>, <InlineCode>path</InlineCode>, <InlineCode>steps</InlineCode> or <InlineCode>unknown</InlineCode>.
                        </Parameter>
                        <Parameter name="tracked.matched.road.speedLimit" type="number">
                            The speed limit of the road, in meters per second.
                        </Parameter>
                        <Parameter name="tracked.matched.heading" type="number">
                            The direction the road runs where the device is, in degrees clockwise from north. Not always present.
                        </Parameter>
                        <Parameter name="tracked.matched.path" type="array of objects">
                            The road the device has traveled since the last update, as a list of points ending at <InlineCode>position</InlineCode>.
                        </Parameter>
                        <Parameter name="tracked.matched.jump" type="boolean">
                            Whether the device appeared somewhere it could not have traveled to from its last position. When true, <InlineCode>path</InlineCode> starts over from here.
                        </Parameter>
                        <Parameter name="tracked.matched.ahead" type="array of objects">
                            The road the device is expected to take next, as a list of points up to the first fork or 3 kilometers. Empty when the device is stopped or braking.
                        </Parameter>
                        <Parameter name="tracked.matched.clear" type="number">
                            The length of the road in <InlineCode>ahead</InlineCode>, in meters. Zero when the device is stopped or braking, and on <InlineCode>service</InlineCode> and <InlineCode>living street</InlineCode> roads, where <InlineCode>ahead</InlineCode> is cut to 30 meters.
                        </Parameter>
                        <Parameter name="tracked.offRoad" type="object">
                            The <InlineCode>latitude</InlineCode> and <InlineCode>longitude</InlineCode> where the device is resting off the road, such as in a parking lot. When present, <InlineCode>matched</InlineCode> is not.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="report-a-batch-of-locations"
                        rightContent={
                            <>
                                <CodeSection snippets={reportBatchRequestSnippets} />
                                <CodeSection title="RESPONSE" snippets={reportLocationResponseSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-2 text-[21px] font-semibold tracking-tight text-ink">Report a batch</h2>
                        <p className="mb-4 font-mono text-[13px] text-ink">
                            <span className={`mr-2 font-semibold ${CONST.HTTP_VERBS.COLORS.POST}`}>POST</span>
                            <InlineCode>{"/devices/{id}/locations/batch"}</InlineCode>
                        </p>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">Report several location updates for a device in one request. Atlas cleans, smooths, and matches each one in the order given, as if each had been sent to <TextLink href="#report-a-location">Report a location</TextLink>.</p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">The response is the update for the last location that was accepted, and it is the only one received by any apps watching this device ID over the WebSocket. If no location was accepted, the response is the rejection of the last one.</p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Path parameters</h3>
                        <Parameter name="id" type="string" isRequired>
                            The unique identifier you assign for this device. Can be no longer than 128 bytes.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Body parameters</h3>
                        <Parameter name="locations" type="array of objects" isRequired>
                            The location updates to report, oldest first. Each one takes the same parameters as <TextLink href="#report-a-location">Report a location</TextLink>. Include <InlineCode>at</InlineCode> on every location, as locations without one all default to the time the request arrives. The request body can be no larger than 64 kilobytes.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="retrieve-a-device"
                        rightContent={
                            <>
                                <CodeSection snippets={retrieveDeviceRequestSnippets} />
                                <CodeSection title="Response" snippets={reportLocationResponseSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-2 text-[21px] font-semibold tracking-tight text-ink">Retrieve a device</h2>
                        <p className="mb-4 font-mono text-[13px] text-ink">
                            <span className={`mr-2 font-semibold ${CONST.HTTP_VERBS.COLORS.GET}`}>GET</span>
                            <InlineCode>{"/devices/{id}"}</InlineCode>
                        </p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">Retrieve the latest update for a device. The <InlineCode>matched</InlineCode> attribute is the last position Atlas matched to a road for this device ID, so it can come from an earlier update than <InlineCode>now</InlineCode>.</p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Path parameters</h3>
                        <Parameter name="id" type="string" isRequired>
                            The unique identifier you assign for this device. Can be no longer than 128 bytes.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="forget-a-device"
                        rightContent={
                            <>
                                <CodeSection snippets={forgetDeviceRequestSnippets} />
                                <CodeSection title="Response" snippets={forgetDeviceResponseSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-2 text-[21px] font-semibold tracking-tight text-ink">Forget a device</h2>
                        <p className="mb-4 font-mono text-[13px] text-ink">
                            <span className={`mr-2 font-semibold ${CONST.HTTP_VERBS.COLORS.DEL}`}>DELETE</span>
                            <InlineCode>{"/devices/{id}"}</InlineCode>
                        </p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">Forget a device. Atlas deletes everything it holds for this device ID. The response the caller receives is also received by any apps watching this device ID over the WebSocket. Reporting a location for this device ID afterwards creates the device again.</p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Path parameters</h3>
                        <Parameter name="id" type="string" isRequired>
                            The unique identifier you assign for this device. Can be no longer than 128 bytes.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="subscribe"
                        rightContent={
                            <>
                                <CodeSection title="SEND" snippets={subscribeSendSnippets} />
                                <CodeSection title="RECEIVE" snippets={subscribeReceiveSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-2 text-[21px] font-semibold tracking-tight text-ink">Subscribe</h2>
                        <p className="mb-4 font-mono text-[13px] text-ink">
                            <span className={`mr-2 font-semibold ${CONST.HTTP_VERBS.COLORS.WS}`}>WS</span>
                            <InlineCode>/subscribe</InlineCode>
                        </p>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">Subscribe to live updates for one or more devices. Your app connects over the WebSocket, sends an <InlineCode>authorize</InlineCode> message with a JWT within 10 seconds, then sends a <InlineCode>subscribe</InlineCode> message with the device IDs it wants to watch. Every message in both directions is JSON with a <InlineCode>type</InlineCode>.</p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">A missing or invalid JWT closes the connection, and so does subscribing before authorizing. To keep watching past the JWT's expiry, send <InlineCode>authorize</InlineCode> again on the same connection with a new JWT.</p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Token claims</h3>
                        <Parameter name="iss" type="string" isRequired>
                            Your <InlineCode>ATLAS_PROJECT_ID</InlineCode>.
                        </Parameter>
                        <Parameter name="devices" type="array of strings" isRequired>
                            The device IDs your app is allowed to watch.
                        </Parameter>
                        <Parameter name="exp" type="number" isRequired>
                            When the JWT expires, in seconds since the Unix epoch. Can be no later than one hour from now.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Messages you send</h3>
                        <Parameter name="authorize" type="token">
                            Authorizes the connection with the JWT in <InlineCode>token</InlineCode>. The JWT must be signed with your <InlineCode>ATLAS_SECRET_KEY</InlineCode> using HS256.
                        </Parameter>
                        <Parameter name="subscribe" type="devices">
                            Starts watching the device IDs in <InlineCode>devices</InlineCode>. Your app immediately receives the latest update for each one, if there is one.
                        </Parameter>
                        <Parameter name="unsubscribe" type="devices">
                            Stops watching the device IDs in <InlineCode>devices</InlineCode>.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Messages you receive</h3>
                        <Parameter name="authorized" type="expires">
                            The JWT was accepted. <InlineCode>expires</InlineCode> is when it expires, as an RFC 3339 time.
                        </Parameter>
                        <Parameter name="update" type="device, tracked">
                            A location was reported for a device ID your app is watching. This is the same response the caller received from <TextLink href="#report-a-location">Report a location</TextLink>.
                        </Parameter>
                        <Parameter name="forgotten" type="device">
                            A device ID your app is watching was forgotten with <TextLink href="#forget-a-device">Forget a device</TextLink>.
                        </Parameter>
                        <Parameter name="heartbeat" type="no fields">
                            Sent every 10 seconds so your app can tell the connection is alive.
                        </Parameter>
                        <Parameter name="error" type="code, message, devices">
                            Something your app sent was refused. <InlineCode>code</InlineCode> identifies the error and <InlineCode>message</InlineCode> says what went wrong. When the JWT doesn't allow some of the device IDs in a <InlineCode>subscribe</InlineCode> message, <InlineCode>devices</InlineCode> lists the ones that were refused. See <TextLink href="#errors">Errors</TextLink> for every code.
                        </Parameter>
                    </SplitLayout>
                    <SplitLayout
                        id="react-native"
                        rightContent={
                            <>
                                <CodeSection snippets={connectSnippets} />
                                <CodeSection snippets={listenerSnippets} />
                            </>
                        }
                    >
                        <h2 className="mb-3 text-[21px] font-semibold tracking-tight text-ink">React Native</h2>
                        <p className="mb-3 max-w-[560px] text-[15px] leading-relaxed">
                            The <InlineCode>@gabekutner/react-native-atlas</InlineCode> SDK connects your app to the <TextLink href="#subscribe">WebSocket</TextLink> and gives you each watched device's position on every frame, so a marker moves smoothly between updates.
                        </p>
                        <p className="mb-8 max-w-[560px] text-[15px] leading-relaxed">
                            The SDK handles authorization for you. It calls your <InlineCode>fetchAuthorizationToken</InlineCode> when it connects, again before the JWT expires, and again when your app watches a device ID the current JWT doesn't list. It reconnects whenever the connection drops.
                        </p>
                        <h3 className="border-b border-line pb-2.5 text-sm font-semibold text-ink">Configuration</h3>
                        <Parameter name="url" type="string" isRequired>
                            The URL of the WebSocket.
                        </Parameter>
                        <Parameter name="authorization.fetchAuthorizationToken" type="(devices: string[]) => Promise<string>" isRequired>
                            A function that asks your backend for a JWT that lists these device IDs.
                        </Parameter>
                        <Parameter name="minimumDelaySeconds" type="number">
                            The shortest time markers are drawn behind live, in seconds. Drawing a little behind leaves time for the next update to arrive. Defaults to 4.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Methods</h3>
                        <Parameter name="ready" type="(config) => Promise<ReactNativeAtlasState>">
                            Configures the SDK. Call it once wherever your app starts, before <InlineCode>connect()</InlineCode>.
                        </Parameter>
                        <Parameter name="connect" type="() => void">
                            Connects to the WebSocket and stays connected until <InlineCode>disconnect()</InlineCode>.
                        </Parameter>
                        <Parameter name="disconnect" type="() => void">
                            Disconnects and stays disconnected until <InlineCode>connect()</InlineCode>.
                        </Parameter>
                        <Parameter name="watch" type="(devices: string[]) => void">
                            Starts watching these device IDs. The hooks call this for you.
                        </Parameter>
                        <Parameter name="unwatch" type="(devices: string[]) => void">
                            Stops watching these device IDs.
                        </Parameter>
                        <Parameter name="getState" type="() => ReactNativeAtlasState">
                            Returns whether <InlineCode>ready()</InlineCode> has been called, the connection's state, and the device IDs being watched.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Hooks</h3>
                        <Parameter name="useMarker" type="(device: string) => MarkerFrame | null">
                            Watches a device ID while the component is mounted. Returns <InlineCode>null</InlineCode> until the first update arrives.
                        </Parameter>
                        <Parameter name="useMarkers" type="(devices: string[]) => ReadonlyMap<string, MarkerFrame>">
                            Watches several device IDs while the component is mounted. Returns a map from device ID to its marker.
                        </Parameter>
                        <Parameter name="useConnectionState" type="() => ConnectionState">
                            Returns <InlineCode>connecting</InlineCode>, <InlineCode>connected</InlineCode>, <InlineCode>reconnecting</InlineCode> or <InlineCode>disconnected</InlineCode>.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">MarkerFrame</h3>
                        <Parameter name="device" type="string">
                            The device ID.
                        </Parameter>
                        <Parameter name="position" type="{latitude: number, longitude: number}">
                            Where to render the marker on this frame.
                        </Parameter>
                        <Parameter name="heading" type="number">
                            The orientation of the device, in degrees clockwise from north.
                        </Parameter>
                        <Parameter name="speed" type="number">
                            The speed the marker is moving, in meters per second.
                        </Parameter>
                        <h3 className="mt-8 border-b border-line pb-2.5 text-sm font-semibold text-ink">Listeners</h3>
                        <Parameter name="onUpdate" type="(update) => void">
                            Called with each update as it arrives for a device ID your app is watching.
                        </Parameter>
                        <Parameter name="onForgotten" type="(device) => void">
                            Called when a device ID your app is watching is forgotten.
                        </Parameter>
                        <Parameter name="onRefused" type="(devices) => void">
                            Called with the device IDs that are still refused after the SDK asked for a new JWT.
                        </Parameter>
                        <Parameter name="onAuthorization" type="(event) => void">
                            Called each time <InlineCode>fetchAuthorizationToken</InlineCode> returns a JWT or fails.
                        </Parameter>
                        <Parameter name="onConnectionChange" type="(state) => void">
                            Called whenever the connection's state changes.
                        </Parameter>
                        <Parameter name="onMarkerFrame" type="(frame) => void">
                            Called on every frame with the marker for each device ID your app is watching.
                        </Parameter>
                        <Parameter name="removeListeners" type="() => void">
                            Removes every listener. Each listener also returns a subscription with its own <InlineCode>remove()</InlineCode>.
                        </Parameter>
                    </SplitLayout>
                </main>
            </div>
        </>
    );
}

DocsPage.displayName = "DocsPage";

export default DocsPage;
