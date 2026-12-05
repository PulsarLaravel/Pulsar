import { format, isValid, parseISO } from 'date-fns';
import { CalendarIcon } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Calendar } from '@/components/ui/calendar';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';

const storedFormat = 'yyyy-MM-dd';

export function DatePicker({
    id,
    name,
    defaultValue,
    invalid,
    required,
}: {
    id: string;
    name: string;
    defaultValue: string | null;
    invalid?: boolean;
    required?: boolean;
}) {
    const [value, setValue] = useState<string | null>(defaultValue);
    const [open, setOpen] = useState(false);
    const selected = value ? parseISO(value) : undefined;
    const shown = selected && isValid(selected) ? format(selected, 'PPP') : null;

    return (
        <>
            <input type="hidden" name={name} value={value ?? ''} required={required} />
            <Popover open={open} onOpenChange={setOpen}>
                <PopoverTrigger asChild>
                    <Button
                        id={id}
                        type="button"
                        variant="outline"
                        className="w-full justify-start font-normal"
                        aria-invalid={invalid}
                        aria-haspopup="dialog"
                    >
                        <CalendarIcon aria-hidden="true" className="size-4 opacity-60" />
                        {shown ?? <span className="text-muted-foreground">Pick a date</span>}
                    </Button>
                </PopoverTrigger>
                <PopoverContent>
                    <Calendar
                        mode="single"
                        selected={selected}
                        defaultMonth={selected}
                        onSelect={(day) => {
                            setValue(day ? format(day, storedFormat) : null);
                            setOpen(false);
                        }}
                    />
                </PopoverContent>
            </Popover>
        </>
    );
}
