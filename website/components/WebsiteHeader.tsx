import CONST from "@website/CONST";
import ReactNativeAtlasLogo from "./ReactNativeAtlasLogo";
import NavigationMenuItem from "./Navigation/NavigationMenuItem";

function WebsiteHeader() {
    return (
        <header className="sticky top-0 z-10 flex h-[60px] items-center gap-3.5 border-b border-line bg-page px-7">
            <ReactNativeAtlasLogo />
            <span className="border-l border-line pl-3.5 text-sm text-dim">API Reference</span>
            <div className="ml-auto">
                <NavigationMenuItem label="GitHub" href={CONST.GITHUB_URL} />
            </div>
        </header>
    );
}

WebsiteHeader.displayName = "WebsiteHeader";

export default WebsiteHeader;
