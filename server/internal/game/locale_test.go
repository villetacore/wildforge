package game

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/villetacore/wildforge/server/internal/i18n"
	"github.com/villetacore/wildforge/server/internal/protocol"
)

func TestRussianPlayerGetsTranslations(t *testing.T) {
	g, p := newTestGame(t)
	locales, err := i18n.Load("../../../content")
	if err != nil {
		t.Fatal(err)
	}
	g.SetLocales(locales)
	g.input(p, protocol.ClientMsg{T: "lang", Opt: "ru"})
	drain(p)
	p.system("Inventory full.")
	b := <-p.out
	if !strings.Contains(string(b), "Инвентарь полон") {
		t.Fatalf("system message not translated: %s", b)
	}
	g.openMenu(p, "spells")
	var d protocol.Dialog
	for len(p.out) > 0 {
		b := <-p.out
		if strings.Contains(string(b), `"dialog"`) {
			json.Unmarshal(b, &d)
		}
	}
	if d.Title != "Книга заклинаний" || !strings.Contains(d.Options[0].Label, "Огненная стрела") {
		t.Fatalf("dialog not translated: %+v", d)
	}
	// Other players keep English.
	g.input(p, protocol.ClientMsg{T: "lang", Opt: "en"})
	drain(p)
	p.system("Inventory full.")
	if b := <-p.out; !strings.Contains(string(b), "Inventory full.") {
		t.Fatalf("english broken: %s", b)
	}
}
