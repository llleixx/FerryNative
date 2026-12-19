package config

import "testing"

func TestFerryNativeDesktopDefaults(t *testing.T) {
	p := PathsUnder(t.TempDir())
	fresh, err := Load(p)
	if err != nil {
		t.Fatal(err)
	}
	if fresh.SyncFile || fresh.ServiceMode != "lan" || fresh.LANDisabled ||
		fresh.LaunchAtLogin || fresh.QuickPasteDisabled || fresh.EffectiveSignalingURL() != "" {
		t.Fatal("unexpected desktop defaults")
	}
	for _, mode := range []string{"custom", "official", "lan"} {
		cfg := fresh
		cfg.ServiceMode = mode
		cfg.CustomSignalingURL = "wss://relay.example.org/signal"
		cfg.OnlyOwnSTUN = true
		cfg.QuickPasteHotkey = "ctrl+shift+f7"
		cfg.SyncFile = true
		cfg.QuickPasteCopyOnly = true
		cfg.Validate()
		if err := Save(p, cfg); err != nil {
			t.Fatal(err)
		}
		got, err := Load(p)
		if err != nil {
			t.Fatal(err)
		}
		if got.ServiceMode != mode || got.CustomSignalingURL != cfg.CustomSignalingURL ||
			got.EffectiveSignalingURL() != cfg.EffectiveSignalingURL() || !got.OnlyOwnSTUN ||
			got.QuickPasteHotkey != cfg.QuickPasteHotkey || !got.SyncFile || !got.QuickPasteCopyOnly {
			t.Fatalf("existing %s settings were not preserved", mode)
		}
	}
}
