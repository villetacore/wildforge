package i18n

import "testing"

func TestRussian(t *testing.T) {
	all, err := Load("../../../content")
	if err != nil {
		t.Fatal(err)
	}
	ru := all["ru"]
	if ru == nil {
		t.Fatal("no ru table")
	}
	cases := map[string]string{
		"Health Potion": "Зелье здоровья",
		"Entering Darkpine Weald (levels 4–11).":   "Вы входите в: Темнохвойная чаща (уровни 4–11).",
		"Elite Ironhide Storm Wolf":                "Элитный Железношкурый Грозовой Волк",
		"Fine Flaming Steel Longsword of the Bear": "Добротный Пылающий Стальной Длинный меч Медведя",
		"+12 Attack":                    "+12 Атака",
		"Rare weapon · item level 7":    "Редкий оружие · уровень предмета 7",
		"Show me your wares.":           "Покажи свои товары.",
		"Not enough mana for Fireball.": "Не хватает маны на «Огненный шар».",
		"Unknown English stays":         "Unknown English stays",
		"Kill 6 Wolves in Velhrad Vale": "Убейте: Волки ×6 — Велградская долина",
		"[Story] The King's Summons":    "[Сюжет] Зов короля",
		"• 3× Mana Potion":              "• 3× Зелье маны",
		"Quest: Ashen Tokens — Bring the tokens to Archmage Libuse": "Задание: Пепельные жетоны — Отнесите жетоны архимагу Либуше",
		"Waystone · Thornwick":       "Путевой камень · Торнвик",
		"Bandit raid near Thornwick": "Набег бандитов: Торнвик",
		"\"I'll find more.\"":        "«Найду ещё.»",
	}
	for en, want := range cases {
		if got := ru.T(en); got != want {
			t.Errorf("%q -> %q, want %q", en, got, want)
		}
	}
	// Names inside words are left alone.
	if got := ru.T("Bearded Rockets"); got != "Bearded Rockets" {
		t.Errorf("partial word replaced: %q", got)
	}
	var nilTable *Table
	if nilTable.T("x") != "x" {
		t.Fatal("nil table must pass through")
	}
}
