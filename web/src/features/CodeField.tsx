import type { Ref, TextareaHTMLAttributes } from 'react';
import { WHILE_TYPING } from '../lib/codeSize';
import { Code } from './code';

interface Props extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  value: string;
  /** Its ending tells the language. */
  path: string;
  field?: Ref<HTMLTextAreaElement>;
}

/** Several lines of code to write in, in the colours of their language. */
export function CodeField({ value, path, field, ...rest }: Props) {
  return (
    <div className="editor__text">
      <div className="editor__layers">
        {/* The field has the letters and the cursor, this has the colours. */}
        <pre className="editor__colors" aria-hidden>
          <Code text={value} path={path} most={WHILE_TYPING} />
          {/* The last line needs something in it to have a height. */}
          {'\n'}
        </pre>
        <textarea
          ref={field}
          value={value}
          wrap="off"
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          {...rest}
        />
      </div>
    </div>
  );
}
