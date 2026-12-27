#!/usr/bin/env python3
"""Keeps the words of the interface short: one sentence that says what a thing does.

Explanations had grown to four paragraphs above one switch, and nobody read them. Whoever needs more than this
says it in the documentation, or behind something that unfolds. A text that has to be longer is named below.
"""
import json
import re
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parent.parent / 'web/src/i18n'
# For Chinese its characters count, without signs and Latin words; for the others every letter without placeholders.
# An error also says what to do, so it may be a little longer.
MOST = {'zh-CN': (28, 34), 'en': (125, 135), 'de': (140, 155)}
LONGER = {
    'about.developer_text': 'the developer about themselves, in their own words',
    'about.license_may': 'what the licence allows, with an address to write to',
}


def length(text: str, language: str) -> int:
    if language == 'zh-CN':
        return len(re.findall(r'[\u4e00-\u9fff]', text))
    return len(re.sub(r'\{\{\w+\}\}', '', text))


def main() -> int:
    wrong = []
    for language, (text_most, error_most) in MOST.items():
        texts = json.loads((FOLDER / f'{language}.json').read_text(encoding='utf-8'))
        wrong += [f'{language}: {key} is named in LONGER, but does not exist' for key in LONGER if key not in texts]
        for key, text in texts.items():
            most = error_most if key.startswith('error.') else text_most
            if key not in LONGER and length(text, language) > most:
                wrong.append(f'{language}: {key} has {length(text, language)}, at most {most}: {text}')
    for line in wrong:
        print(line)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
