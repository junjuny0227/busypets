import { Fragment, type ReactNode } from 'react';

/**
 * Renders a message with the little markup the README uses: `code` and **bold**, plus {name}
 * placeholders filled with React nodes (links). Everything else stays plain text.
 */
export function Rich({ text, vars = {} }: { text: string; vars?: Record<string, ReactNode> }) {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*|\{\w+\})/g);
  return (
    <>
      {parts.map((part, i) => {
        // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one message never reorder.
        const key = i;
        if (part.startsWith('`') && part.endsWith('`') && part.length > 1)
          return <code key={key}>{part.slice(1, -1)}</code>;
        if (part.startsWith('**') && part.endsWith('**') && part.length > 4)
          return (
            <strong key={key}>
              <Rich text={part.slice(2, -2)} vars={vars} />
            </strong>
          );
        const name = part.match(/^\{(\w+)\}$/)?.[1];
        if (name && name in vars) return <Fragment key={key}>{vars[name]}</Fragment>;
        return part ? <Fragment key={key}>{part}</Fragment> : null;
      })}
    </>
  );
}
