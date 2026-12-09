import Head from "next/head";
import CONST from "@website/CONST";
import Button from "@components/Button";
import HeroMap from "@components/HeroMap";
import type {RoutePoint, RouteRoad} from "@components/HeroMap/types";

const route: RoutePoint[] = [
    {x: 598.2, y: 554.2},
    {x: 643.3, y: 504.4},
    {x: 720.3, y: 400.7},
    {x: 759.9, y: 422.9},
    {x: 777.5, y: 429.8},
    {x: 802.9, y: 432.5},
    {x: 791.9, y: 465.7},
    {x: 776.4, y: 534.8},
    {x: 776.4, y: 551.4},
    {x: 779.8, y: 573.5},
    {x: 812.8, y: 559.7},
    {x: 862.3, y: 543.1},
    {x: 908.5, y: 532},
    {x: 1035, y: 514.1},
    {x: 1345.3, y: 474},
    {x: 1465.3, y: 456},
    {x: 1542.3, y: 433.9},
];

const roads: RouteRoad[] = [
    {name: "West Portal Avenue", firstPoint: 0, speed: 36, stopDistance: 0},
    {name: "Ulloa Street", firstPoint: 2, speed: 36, stopDistance: 38},
    {name: "Claremont Boulevard", firstPoint: 5, speed: 36, stopDistance: 38},
    {name: "Portola Drive", firstPoint: 9, speed: 56, stopDistance: 70},
];

function Home() {
    return (
        <>
            <Head>
                <title>Atlas</title>
            </Head>
            <section className="relative flex h-dvh flex-col overflow-hidden bg-panel">
                <div className="absolute inset-0 hidden lg:block">
                    <HeroMap image="/hero-map.svg" viewBox="0 0 1440 820" route={route} roads={roads} />
                </div>
                <div className="relative z-10 max-w-[668px] px-5 pt-[88px] lg:px-12 lg:pt-[210px]">
                    <h1 className="text-[40px] leading-[1.02] font-semibold tracking-[-0.035em] text-white lg:text-[76px]">Live locations, matched to the road.</h1>
                    <p className="mt-4 max-w-[520px] text-base leading-[1.6] text-on-panel lg:mt-6 lg:text-lg">Report each location your backend receives. Atlas cleans it, smooths it, and matches it to a road, then sends the result to your app so a marker moves smoothly along the street.</p>
                    <div className="mt-6 flex gap-3 lg:mt-[34px]">
                        <Button href={CONST.ROUTES.SIGN_UP}>Get started</Button>
                        <Button href={CONST.ROUTES.DOCS} isOutlined>Read the docs</Button>
                    </div>
                </div>
                <div className="relative mt-4 mb-9 min-h-0 flex-1 lg:hidden">
                    <HeroMap image="/hero-map.svg" viewBox="570 335 560 265" route={route.slice(0, 14)} roads={roads} isContained />
                </div>
                <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer" className="absolute right-5 bottom-3 text-xs text-on-panel-dim hover:text-white lg:right-12 lg:bottom-4">© OpenStreetMap contributors</a>
            </section>
        </>
    );
}

Home.displayName = "Home";

export default Home;
