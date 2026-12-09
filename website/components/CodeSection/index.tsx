import type {ValueOf} from "type-fest";
import {useState} from "react";
import CONST from "@website/CONST";
import {Highlight} from "prism-react-renderer";
import theme from "./theme";
import type CodeSectionProps from "./types";

function CodeSection({title, snippets}: CodeSectionProps) {
    const languages = Object.values(CONST.CODE_LANGUAGES).filter((language) => language in snippets);
    const [isCopied, setIsCopied] = useState(false);
    const [selectedLanguage, setSelectedLanguage] = useState<ValueOf<typeof CONST.CODE_LANGUAGES>>(languages[0]);

    const code = snippets[selectedLanguage] ?? "";

    const setClipboard = () => {
        navigator.clipboard
            .writeText(code)
            .then(() => {
                setIsCopied(true);
                setTimeout(() => setIsCopied(false), CONST.CODE_COPIED_DURATION);
            });
    };

    return (
        <div className="flex min-h-0 flex-col overflow-hidden rounded-[10px] border border-line bg-soft">
            <div className="flex flex-none items-center border-b border-panel-line pl-2.5 pr-4">
                {title ? (
                    <span className="px-2.5 pt-2.5 pb-2 text-[12.5px] text-code-comment">{title}</span>
                ) : (
                    <div className="flex overflow-x-auto">
                        {languages.map((language) => (
                            <button key={language} onClick={() => setSelectedLanguage(language)} className={`cursor-pointer border-b-2 px-2.5 pt-2.5 pb-2 text-[12.5px] whitespace-nowrap ${language === selectedLanguage ? "border-code-constant text-white" : "border-transparent text-dim hover:text-code"}`}>
                                {language}
                            </button>
                        ))}
                    </div>
                )}
                <button onClick={setClipboard} className="ml-auto cursor-pointer pl-4 text-xs text-dim hover:text-code">
                    {isCopied ? "Copied" : "Copy"}
                </button>
            </div>
            <Highlight theme={theme} code={code} language={CONST.CODE_GRAMMARS[selectedLanguage]}>
                {({tokens, getLineProps, getTokenProps}) => (
                    <pre className="min-h-0 overflow-auto py-4 font-mono text-[12.5px] leading-[1.65]">
                        {tokens.map((line, index) => (
                            <div key={index} {...getLineProps({line, className: "flex pr-[18px]"})}>
                                <span className="w-11 flex-none pr-4 text-right text-dim select-none">{index + 1}</span>
                                <span>
                                    {line.map((token, tokenIndex) => (
                                        <span key={tokenIndex} {...getTokenProps({token})} />
                                    ))}
                                </span>
                            </div>
                        ))}
                    </pre>
                )}
            </Highlight>
        </div>
    );
}

CodeSection.displayName = "CodeSection";

export default CodeSection;
