import type {ReactNode} from "react";

type SplitLayoutProps = {
    /** The id the sidebar links to */
    id: string;

    /** The content of the left column */
    children: ReactNode;

    /** The content of the right column */
    rightContent?: ReactNode;
};

function SplitLayout({id, children, rightContent}: SplitLayoutProps) {
    return (
        <section id={id} className="grid scroll-mt-[60px] grid-cols-[minmax(0,1fr)_524px] gap-14 border-b border-line py-11 pr-10 pl-12">
            <div>{children}</div>
            <div className="sticky top-[84px] flex flex-col gap-4 self-start [&>*]:max-h-[calc((100vh-124px)/2)]">{rightContent}</div>
        </section>
    );
}

SplitLayout.displayName = "SplitLayout";

export default SplitLayout;
export type {SplitLayoutProps};
