package game

import (
	"github.com/villetacore/wildforge/server/internal/content"
	"github.com/villetacore/wildforge/server/internal/i18n"
	"github.com/villetacore/wildforge/server/internal/protocol"
)

// SetLocales installs translation tables (language code -> table). Players
// whose language has no table receive English.
func (g *Game) SetLocales(t map[string]*i18n.Table) { g.locales = t }

func (g *Game) setLang(p *Player, lang string) {
	p.Lang = lang
	p.tr = g.locales[lang]
	p.invSig = "" // resend inventory with translated names
}

func trGear(tr *i18n.Table, s *content.Stack) *content.Stack {
	if s == nil || s.G == nil {
		return s
	}
	g := *s.G
	g.Name = tr.T(g.Name)
	g.Lines = make([]string, len(s.G.Lines))
	for i, l := range s.G.Lines {
		g.Lines[i] = tr.T(l)
	}
	cp := *s
	cp.G = &g
	return &cp
}

// localize returns a translated copy of an outgoing message.
func localize(tr *i18n.Table, v any) any {
	switch m := v.(type) {
	case protocol.Chat:
		if m.From == "" {
			m.Text = tr.T(m.Text)
		}
		return m
	case protocol.Error:
		m.Message = tr.T(m.Message)
		return m
	case protocol.Dialog:
		m.Title, m.Sub, m.Text, m.Prompt = tr.T(m.Title), tr.T(m.Sub), tr.T(m.Text), tr.T(m.Prompt)
		opts := make([]protocol.Option, len(m.Options))
		for i, o := range m.Options {
			o.Label, o.Hint = tr.T(o.Label), tr.T(o.Hint)
			opts[i] = o
		}
		m.Options = opts
		return m
	case protocol.State:
		y := &m.You
		y.Zone, y.Title, y.Weapon, y.Armor = tr.T(y.Zone), tr.T(y.Title), tr.T(y.Weapon), tr.T(y.Armor)
		st := make([]protocol.StatusView, len(y.Statuses))
		for i, s := range y.Statuses {
			s.Name = tr.T(s.Name)
			st[i] = s
		}
		y.Statuses = st
		sp := make([]protocol.SpellSlot, len(y.Spells))
		for i, s := range y.Spells {
			s.Name = tr.T(s.Name)
			sp[i] = s
		}
		y.Spells = sp
		mk := make([]protocol.Mark, len(y.Marks))
		for i, s := range y.Marks {
			s.Label = tr.T(s.Label)
			mk[i] = s
		}
		y.Marks = mk
		qs := make([]protocol.QuestView, len(y.Quests))
		for i, q := range y.Quests {
			q.Title, q.Step = tr.T(q.Title), tr.T(q.Step)
			qs[i] = q
		}
		y.Quests = qs
		if len(y.Hints) > 0 {
			hints := make([]string, len(y.Hints))
			for i, h := range y.Hints {
				hints[i] = tr.T(h)
			}
			y.Hints = hints
		}
		ev := make([]protocol.EventView, len(y.Events))
		for i, e := range y.Events {
			e.Name = tr.T(e.Name)
			ev[i] = e
		}
		y.Events = ev
		if y.Inventory != nil {
			inv := make([]content.Stack, len(*y.Inventory))
			for i := range *y.Inventory {
				inv[i] = *trGear(tr, &(*y.Inventory)[i])
			}
			y.Inventory = &inv
			eq := make(map[string]*content.Stack, len(y.Equip))
			for k, s := range y.Equip {
				eq[k] = trGear(tr, s)
			}
			y.Equip = eq
		}
		for i := range m.Enemies {
			m.Enemies[i].Name = tr.T(m.Enemies[i].Name)
		}
		for i := range m.Players {
			m.Players[i].Title = tr.T(m.Players[i].Title)
		}
		for i := range m.Pets {
			m.Pets[i].Name = tr.T(m.Pets[i].Name)
		}
		for i := range m.Fx {
			m.Fx[i].Text = tr.T(m.Fx[i].Text)
		}
		return m
	}
	return v
}
