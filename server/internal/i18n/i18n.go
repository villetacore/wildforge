// Package i18n translates the text the server generates (dialogs, system
// messages, names of generated monsters and gear) using dictionaries in
// content/locale/<lang>.json. English is the source language.
//
// A dictionary has exact "phrases" (also used as names inside longer texts)
// and regular-expression "patterns" for messages with numbers or names in
// them: ["^Entering (.+) \\(levels (\\d+)–(\\d+)\\)\\.$", "Вы входите в {1} ..."].
// Captured groups are translated recursively. Anything unknown stays English.
package i18n

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"unicode"
)

type pattern struct {
	re  *regexp.Regexp
	out string
}

type Table struct {
	phrases  map[string]string
	patterns []pattern
	names    []string // phrase keys, longest first, for replacement inside texts
	cache    map[string]string
}

type file struct {
	Phrases  map[string]string `json:"phrases"`
	Patterns [][2]string       `json:"patterns"`
}

// Load reads every content/locale/*.json file, keyed by language code.
func Load(contentDir string) (map[string]*Table, error) {
	out := map[string]*Table{}
	files, _ := filepath.Glob(filepath.Join(contentDir, "locale", "*.json"))
	for _, f := range files {
		data, err := os.ReadFile(f)
		if err != nil {
			return nil, err
		}
		var raw file
		if err := json.Unmarshal(data, &raw); err != nil {
			return nil, fmt.Errorf("%s: %w", f, err)
		}
		t := &Table{phrases: raw.Phrases, cache: map[string]string{}}
		for _, p := range raw.Patterns {
			re, err := regexp.Compile(p[0])
			if err != nil {
				return nil, fmt.Errorf("%s: pattern %q: %w", f, p[0], err)
			}
			t.patterns = append(t.patterns, pattern{re, p[1]})
		}
		for k := range t.phrases {
			if len([]rune(k)) >= 3 {
				t.names = append(t.names, k)
			}
		}
		sort.Slice(t.names, func(a, b int) bool {
			if len(t.names[a]) != len(t.names[b]) {
				return len(t.names[a]) > len(t.names[b])
			}
			return t.names[a] < t.names[b]
		})
		out[strings.TrimSuffix(filepath.Base(f), ".json")] = t
	}
	return out, nil
}

// T translates a text; a nil table returns it unchanged.
func (t *Table) T(s string) string {
	if t == nil || s == "" {
		return s
	}
	if v, ok := t.cache[s]; ok {
		return v
	}
	v := t.translate(s)
	if len(t.cache) > 50000 {
		t.cache = map[string]string{}
	}
	t.cache[s] = v
	return v
}

func (t *Table) translate(s string) string {
	if strings.Contains(s, "\n") {
		lines := strings.Split(s, "\n")
		for i, l := range lines {
			lines[i] = t.T(l)
		}
		return strings.Join(lines, "\n")
	}
	if v, ok := t.phrases[s]; ok {
		return v
	}
	trimmed := strings.TrimSpace(s)
	if trimmed != s {
		if v, ok := t.phrases[trimmed]; ok {
			return strings.Replace(s, trimmed, v, 1)
		}
	}
	for _, p := range t.patterns {
		m := p.re.FindStringSubmatch(s)
		if m == nil {
			continue
		}
		out := p.out
		for i := len(m) - 1; i >= 1; i-- {
			out = strings.ReplaceAll(out, fmt.Sprintf("{%d}", i), t.T(m[i]))
		}
		return out
	}
	return t.replaceNames(s)
}

// replaceNames swaps known names inside a longer text, on word boundaries.
func (t *Table) replaceNames(s string) string {
	for _, k := range t.names {
		if !strings.Contains(s, k) {
			continue
		}
		var b strings.Builder
		rest := s
		for {
			i := strings.Index(rest, k)
			if i < 0 {
				b.WriteString(rest)
				break
			}
			before := i == 0 || !isWord(lastRune(rest[:i]))
			after := i+len(k) == len(rest) || !isWord(firstRune(rest[i+len(k):]))
			b.WriteString(rest[:i])
			if before && after {
				b.WriteString(t.phrases[k])
			} else {
				b.WriteString(k)
			}
			rest = rest[i+len(k):]
		}
		s = b.String()
	}
	return s
}

func isWord(r rune) bool { return unicode.IsLetter(r) || unicode.IsDigit(r) || r == '_' }

func firstRune(s string) rune {
	for _, r := range s {
		return r
	}
	return 0
}

func lastRune(s string) rune {
	r := []rune(s)
	if len(r) == 0 {
		return 0
	}
	return r[len(r)-1]
}
