import type {ReactNode} from "react";

type InlineCodeProps = {
    /** The code shown within a sentence */
    children: ReactNode;
};

function InlineCode({children}: InlineCodeProps) {
    return <code className="rounded border border-line bg-soft px-1.5 py-0.5 font-mono text-[13px] text-ink">{children}</code>;
}

InlineCode.displayName = "InlineCode";

export default InlineCode;
