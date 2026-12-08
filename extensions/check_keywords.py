#!/usr/bin/env python3
"""Keep the VS Code grammar in sync with the interpreter's keyword list.

The grammar is JSON with a few regex `match` strings. This script reads the
keyword table out of `src/keyword_list.rs` and compares it with the words the
grammar highlights, so adding or removing a keyword fails CI until both sides
agree.

Usage: python3 extensions/check_keywords.py
Exit code: 0 when in sync, 1 otherwise.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEYWORD_SOURCE = ROOT / "src" / "keyword_list.rs"
COMPONENTS_SOURCE = ROOT / "src" / "components.rs"
GRAMMAR = ROOT / "extensions" / "syntaxes" / "framyr.tmLanguage.json"

# Render options are accepted by render() rather than a component, so they are
# not in components.rs.
RENDER_OPTIONS = {"title", "lang"}

ARM_RE = re.compile(r'^\s*((?:"[^"]+"\s*\|\s*)*"[^"]+")\s*=>', re.MULTILINE)
WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def rust_keywords(text: str) -> set[str]:
    """Every word mapped by keywords_lookup, ignoring the Identifier fallback."""
    body = text.split("pub fn keywords_lookup", 1)[1]
    body = body.split("pub fn is_element_keyword", 1)[0]
    words: set[str] = set()
    for arm in ARM_RE.finditer(body):
        words.update(re.findall(r'"([^"]+)"', arm.group(1)))
    return words


def rust_events(text: str) -> set[str]:
    """Event names accepted by is_event_name."""
    body = text.split("pub fn is_event_name", 1)[1]
    body = body.split("pub fn is_attribute_keyword", 1)[0]
    return set(re.findall(r'"([^"]+)"', body))


def rust_attribute_keywords(text: str) -> set[str]:
    """Attribute words mapped by attribute_name, without the fallback."""
    body = text.split("pub fn attribute_name", 1)[1]
    body = body.split("pub fn event_html_name", 1)[0]
    words: set[str] = set()
    for arm in ARM_RE.finditer(body):
        words.update(re.findall(r'"([^"]+)"', arm.group(1)))
    return {word for word in words if not word.startswith("?")}


def rust_component_options(text: str) -> set[str]:
    """Every literal in a ComponentSpec `options` list."""
    options: set[str] = set()
    for block in re.findall(r"options:\s*&\[([^\]]*)\]", text):
        options.update(re.findall(r'"([^"]+)"', block))
    return options


def rust_common_attributes(text: str) -> set[str]:
    """The literals in COMMON_ATTRIBUTES."""
    match = re.search(r"COMMON_ATTRIBUTES[^=]*=\s*&\[([^\]]*)\]", text)
    return set(re.findall(r'"([^"]+)"', match.group(1))) if match else set()


def grammar_words(pattern: str) -> set[str]:
    """Literal alternatives of a grammar regex, ignoring character classes."""
    words: set[str] = set()
    for group in re.findall(r"\(([^)]*)\)", pattern):
        words.update(word for word in group.split("|") if WORD_RE.fullmatch(word))
    if not words:
        plain = pattern.replace(r"\b", "")
        if WORD_RE.fullmatch(plain):
            words.add(plain)
    return words


def main() -> int:
    keyword_source = KEYWORD_SOURCE.read_text(encoding="utf-8")
    keywords = rust_keywords(keyword_source)
    events = rust_events(keyword_source)
    attribute_keywords = rust_attribute_keywords(keyword_source)
    components_source = COMPONENTS_SOURCE.read_text(encoding="utf-8")
    component_options = rust_component_options(components_source)
    common_attributes = rust_common_attributes(components_source)
    attributes = (
        attribute_keywords | common_attributes | events | component_options | RENDER_OPTIONS
    )

    grammar = json.loads(GRAMMAR.read_text(encoding="utf-8"))
    repo = grammar["repository"]

    grammar_keywords: set[str] = set()
    for pattern in repo["keywords"]["patterns"]:
        grammar_keywords |= grammar_words(pattern["match"])
    grammar_elements = grammar_words(repo["elements"]["match"])
    grammar_attributes = grammar_words(repo["attributes"]["match"])
    highlighted = grammar_keywords | grammar_elements | grammar_attributes

    failures = []

    missing = sorted(keywords - highlighted)
    if missing:
        failures.append(
            "keyword_list.rs defines words the grammar does not highlight: "
            + ", ".join(missing)
        )

    stale = sorted((grammar_keywords | grammar_elements) - keywords)
    if stale:
        failures.append(
            "the grammar highlights words not defined in keyword_list.rs: "
            + ", ".join(stale)
        )

    missing_attributes = sorted(attributes - grammar_attributes)
    if missing_attributes:
        failures.append(
            "the source defines attributes/events/options the grammar does not highlight: "
            + ", ".join(missing_attributes)
        )

    stale_attributes = sorted(grammar_attributes - attributes)
    if stale_attributes:
        failures.append(
            "the grammar highlights attributes/events/options not defined in the source: "
            + ", ".join(stale_attributes)
        )

    if failures:
        print(f"{GRAMMAR.relative_to(ROOT)} is out of sync with the interpreter sources:")
        for failure in failures:
            print(f"  - {failure}")
        return 1

    print(
        f"Grammar matches the interpreter sources "
        f"({len(keywords)} keywords, {len(grammar_elements)} elements, "
        f"{len(grammar_attributes)} attributes)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
