import { indentWithTab } from '@codemirror/commands';
import { javascript } from '@codemirror/lang-javascript';
import { indentUnit, syntaxHighlighting } from '@codemirror/language';
import { EditorView, keymap } from '@codemirror/view';
import { classHighlighter } from '@lezer/highlight';
import { basicSetup } from 'codemirror';
import { useEffect, useEffectEvent, useRef } from 'react';

/** Edits TypeScript. Colors are in `app.css`, so they can follow the system's light or dark mode. */
export function Editor({
    initial,
    onChange,
    onSave,
}: {
    initial: string;
    onChange: (code: string) => void;
    onSave: () => void;
}) {
    const container = useRef<HTMLDivElement>(null);
    const change = useEffectEvent(onChange);
    const save = useEffectEvent(onSave);
    const start = useEffectEvent(() => initial);

    useEffect(() => {
        const view = new EditorView({
            parent: container.current!,
            doc: start(),
            extensions: [
                keymap.of([
                    {
                        key: 'Mod-s',
                        run: () => {
                            save();
                            return true;
                        },
                    },
                    // Pressing Escape first makes Tab move the focus instead...
                    indentWithTab,
                ]),
                basicSetup,
                javascript({ jsx: true, typescript: true }),
                syntaxHighlighting(classHighlighter),
                indentUnit.of('    '),
                EditorView.contentAttributes.of({ 'aria-label': 'Code' }),
                EditorView.updateListener.of((update) => {
                    if (update.docChanged) change(update.state.doc.toString());
                }),
            ],
        });

        return () => view.destroy();
    }, []);

    return <div ref={container} className="editor h-full overflow-hidden rounded-xl" />;
}
