// Adapted from shadcn/ui (MIT).
import * as React from 'react';
import * as ProgressPrimitive from '@radix-ui/react-progress';
import { cn } from '../../lib/utils';
export function Progress({ className, value, ...props }: React.ComponentProps<typeof ProgressPrimitive.Root>) {
  return <ProgressPrimitive.Root className={cn('relative h-1.5 w-full overflow-hidden rounded-full bg-secondary', className)} value={value} {...props}><ProgressPrimitive.Indicator className={cn('h-full w-full flex-1 bg-primary transition-transform duration-200', value == null && 'progress-indeterminate')} style={value == null ? undefined : { transform: `translateX(-${100 - Math.max(0, Math.min(100, value))}%)` }} /></ProgressPrimitive.Root>;
}
