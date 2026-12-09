import {useState} from "react";
import type {ChangeEvent, ReactNode} from "react";
import {FiEye, FiEyeOff} from "react-icons/fi";

type TextInputProps = {
    /** The kind of value the input takes */
    type: "email" | "password";

    /** The text shown while the input is empty */
    placeholder: string;

    /** The icon shown at the start of the input */
    icon: ReactNode;

    /** The text in the input */
    value?: string;

    /** Receives the text whenever it changes */
    onChangeText?: (text: string) => void;
};

function TextInput({type, placeholder, icon, value, onChangeText}: TextInputProps) {
    const [isVisible, setIsVisible] = useState(false);

    const setVisibilityToggled = () => {
        setIsVisible(!isVisible);
    };

    const setText = (event: ChangeEvent<HTMLInputElement>) => {
        onChangeText?.(event.target.value);
    };

    return (
        <label className="flex h-11 items-center gap-3 rounded-xl border border-line bg-soft px-3.5 text-lg text-dim focus-within:border-accent">
            {icon}
            <input type={isVisible ? "text" : type} placeholder={placeholder} value={value} onChange={setText} autoComplete={type === "password" ? "new-password" : "off"} className="min-w-0 flex-1 bg-transparent text-sm text-ink outline-none placeholder:text-dim" />
            {type === "password" && (
                <button type="button" aria-label={isVisible ? "Hide password" : "Show password"} onClick={setVisibilityToggled} className="cursor-pointer hover:text-ink">
                    {isVisible ? <FiEye /> : <FiEyeOff />}
                </button>
            )}
        </label>
    );
}

TextInput.displayName = "TextInput";

export default TextInput;
