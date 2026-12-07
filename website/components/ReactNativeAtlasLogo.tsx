import Image from "next/image";
import Link from "next/link";
import CONST from "@website/CONST";

function ReactNativeAtlasLogo() {
    return (
        <Link href={CONST.ROUTES.DOCS} className="flex items-center gap-2.5 text-[17px] font-semibold text-ink">
            <Image src="/atlas-logo.svg" alt="Atlas Logo" width={26} height={26} preload />
            Atlas
        </Link>
    );
}

ReactNativeAtlasLogo.displayName = "ReactNativeAtlasLogo";

export default ReactNativeAtlasLogo;
