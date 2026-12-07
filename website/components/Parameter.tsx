import type {ReactNode} from "react";

type ParameterProps = {
    /** The parameter's name as it's sent */
    name: string;

    /** The parameter's type */
    type: string;

    /** Whether the request fails without the parameter */
    isRequired?: boolean;

    /** What the parameter means */
    children: ReactNode;
};

function Parameter({name, type, isRequired = false, children}: ParameterProps) {
    return (
        <div className="border-b border-line py-3.5">
            <div className="mb-1 flex items-baseline gap-2.5">
                <span className="font-mono text-[13.5px] font-semibold text-ink">{name}</span>
                <span className="text-[13px] text-dim">{type}</span>
                {isRequired && <span className="text-[11.5px] text-required">required</span>}
            </div>
            <p className="text-sm leading-relaxed">{children}</p>
        </div>
    );
}

Parameter.displayName = "Parameter";

export default Parameter;
