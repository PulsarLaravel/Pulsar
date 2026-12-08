import { Check, Monitor, Moon, Sun } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { type Theme, useTheme } from '@/lib/theme';

const themes = [
    { value: 'light', label: 'Light', Icon: Sun },
    { value: 'dark', label: 'Dark', Icon: Moon },
    { value: 'system', label: 'System', Icon: Monitor },
] as const satisfies readonly { value: Theme; label: string; Icon: typeof Sun }[];

export function ThemeMenu() {
    const [theme, setTheme] = useTheme();
    const [open, setOpen] = useState(false);
    const current = themes.find((option) => option.value === theme) ?? themes[2];
    const group = useRef<HTMLDivElement>(null);

    function radios() {
        return Array.from(group.current?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? []);
    }

    function move(event: KeyboardEvent) {
        const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
        if (step === undefined) {
            return;
        }
        event.preventDefault();
        const index = themes.findIndex((option) => option.value === theme);
        const next = (index + step + themes.length) % themes.length;
        setTheme(themes[next].value);
        radios()[next]?.focus();
    }

    return (
        <Popover open={open} onOpenChange={setOpen}>
            <PopoverTrigger asChild>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    aria-label={`Theme: ${current.label}`}
                    title={`Theme: ${current.label}`}
                    className="size-8 shrink-0 text-muted-foreground"
                >
                    <current.Icon aria-hidden="true" className="size-4" />
                </Button>
            </PopoverTrigger>
            <PopoverContent
                align="end"
                className="w-36 rounded-md p-1"
                onOpenAutoFocus={(event) => {
                    event.preventDefault();
                    radios().find((radio) => radio.getAttribute('aria-checked') === 'true')?.focus();
                }}
            >
                <div ref={group} role="radiogroup" aria-label="Theme" className="grid" onKeyDown={move}>
                    {themes.map(({ value, label, Icon }) => (
                        <button
                            key={value}
                            type="button"
                            role="radio"
                            aria-checked={value === theme}
                            tabIndex={value === theme
                                ? 0
                                : -1}
                            onClick={() => {
                                setTheme(value);
                                setOpen(false);
                            }}
                            className="flex items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-[13px] outline-none hover:bg-muted focus-visible:bg-muted"
                        >
                            <Icon aria-hidden="true" className="size-4 text-muted-foreground" />
                            {label}
                            {value === theme && <Check aria-hidden="true" className="ml-auto size-3.5" />}
                        </button>
                    ))}
                </div>
            </PopoverContent>
        </Popover>
    );
}
