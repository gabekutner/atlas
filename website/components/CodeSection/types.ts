import type {ValueOf} from "type-fest";
import type CONST from "@website/CONST";

type CodeSectionProps = {
    /** The text shown in the header in place of the language tabs */
    title?: string;

    /** The code to show for each language, keyed by the language's name */
    snippets: Partial<Record<ValueOf<typeof CONST.CODE_LANGUAGES>, string>>;
};

export default CodeSectionProps;
