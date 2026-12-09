import {useRouter} from "next/router";
import {useState} from "react";
import CONST from "@website/CONST";
import Button from "./Button";
import ReactNativeAtlasLogo from "./ReactNativeAtlasLogo";
import NavigationHeaderItem from "./Navigation/NavigationHeaderItem";

function WebsiteHeader() {
    const {pathname} = useRouter();
    const [isMenuOpen, setIsMenuOpen] = useState(false);

    const setMenuToggled = () => {
        setIsMenuOpen(!isMenuOpen);
    };

    const setMenuClosed = () => {
        setIsMenuOpen(false);
    };

    if (pathname === CONST.ROUTES.SIGN_IN || pathname === CONST.ROUTES.SIGN_UP || pathname === CONST.ROUTES.FORGOT_PASSWORD || pathname === CONST.ROUTES.RESET_PASSWORD) {
        return null;
    }

    return (
        <header className={`inset-x-0 top-0 z-20 flex h-[60px] items-center gap-9 px-5 text-ink lg:px-12 ${pathname === CONST.ROUTES.HOME ? "absolute" : "sticky border-b border-line bg-page"}`}>
            <ReactNativeAtlasLogo />
            <nav className="hidden h-full gap-7 text-on-panel-dim lg:flex">
                <NavigationHeaderItem label="Product" href={CONST.ROUTES.HOME} />
                <NavigationHeaderItem label="Docs" href={CONST.ROUTES.DOCS} />
                <NavigationHeaderItem label="Pricing" href={CONST.ROUTES.PRICING} />
                <NavigationHeaderItem label="GitHub" href={CONST.GITHUB_URL} />
            </nav>
            <div className="ml-auto hidden h-full items-center gap-5 text-on-panel-dim lg:flex">
                <NavigationHeaderItem label="Sign in" href={CONST.ROUTES.SIGN_IN} />
                <Button href={CONST.ROUTES.SIGN_UP} isSmall>Get started</Button>
            </div>
            <button type="button" aria-label="Menu" aria-expanded={isMenuOpen} onClick={setMenuToggled} className="ml-auto flex h-9 w-9 flex-col items-center justify-center gap-[5px] lg:hidden">
                <span className={`h-0.5 w-5 rounded-full bg-current transition-transform duration-200 ${isMenuOpen ? "translate-y-[7px] rotate-45" : ""}`} />
                <span className={`h-0.5 w-5 rounded-full bg-current transition-opacity duration-200 ${isMenuOpen ? "opacity-0" : ""}`} />
                <span className={`h-0.5 w-5 rounded-full bg-current transition-transform duration-200 ${isMenuOpen ? "-translate-y-[7px] -rotate-45" : ""}`} />
            </button>
            {isMenuOpen && (
                <nav onClick={setMenuClosed} className="absolute inset-x-0 top-[60px] flex flex-col items-start border-b border-line bg-page px-5 pb-5 text-on-panel-dim lg:hidden [&>a]:h-12">
                    <NavigationHeaderItem label="Product" href={CONST.ROUTES.HOME} />
                    <NavigationHeaderItem label="Docs" href={CONST.ROUTES.DOCS} />
                    <NavigationHeaderItem label="Pricing" href={CONST.ROUTES.PRICING} />
                    <NavigationHeaderItem label="GitHub" href={CONST.GITHUB_URL} />
                    <NavigationHeaderItem label="Sign in" href={CONST.ROUTES.SIGN_IN} />
                    <div className="pt-3">
                        <Button href={CONST.ROUTES.SIGN_UP} isSmall>Get started</Button>
                    </div>
                </nav>
            )}
        </header>
    );
}

WebsiteHeader.displayName = "WebsiteHeader";

export default WebsiteHeader;
