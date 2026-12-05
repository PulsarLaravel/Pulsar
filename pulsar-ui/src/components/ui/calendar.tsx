import type * as React from 'react';
import { DayPicker } from 'react-day-picker';

import { buttonVariants } from '@/components/ui/button';
import { cn } from '@/lib/utils';

function Calendar({ className, classNames, showOutsideDays = true, ...props }: React.ComponentProps<typeof DayPicker>) {
    return (
        <DayPicker
            showOutsideDays={showOutsideDays}
            className={cn('p-3', className)}
            classNames={{
                months: 'flex flex-col gap-4 sm:flex-row',
                month: 'flex flex-col gap-4',
                month_caption: 'flex h-7 items-center justify-center',
                caption_label: 'text-sm font-medium',
                nav: 'absolute inset-x-3 top-3 flex items-center justify-between',
                button_previous: cn(buttonVariants({ variant: 'outline' }), 'size-7 p-0 opacity-70 hover:opacity-100'),
                button_next: cn(buttonVariants({ variant: 'outline' }), 'size-7 p-0 opacity-70 hover:opacity-100'),
                month_grid: 'w-full border-collapse',
                weekdays: 'flex',
                weekday: 'w-8 text-[0.8rem] font-normal text-muted-foreground',
                week: 'mt-2 flex w-full',
                day: 'relative size-8 p-0 text-center text-sm',
                day_button: cn(
                    buttonVariants({ variant: 'ghost' }),
                    'size-8 p-0 font-normal aria-selected:opacity-100',
                ),
                selected: 'bg-primary text-primary-foreground rounded-md',
                today: 'font-semibold',
                outside: 'text-muted-foreground opacity-50',
                disabled: 'text-muted-foreground opacity-50',
                hidden: 'invisible',
                ...classNames,
            }}
            {...props}
        />
    );
}

export { Calendar };
