package main

import (
	"encoding/json"
	"flag"
	"log"
	"os"
	"path/filepath"
	"time"

	"moonrise/server/internal/platform"
)

func main() {
	out := flag.String("out", "../apps/web/demo", "output directory")
	flag.Parse()
	s := platform.NewStore(42, time.Date(2026, 12, 1, 15, 0, 0, 0, time.UTC))
	files := map[string]any{
		"overview.json":  s.Overview(),
		"trades.json":    s.Trades(),
		"backtests.json": s.Backtests(),
		"scanner.json":   s.Scanner(),
		"learning.json":  s.Learning(),
		"risk.json":      s.Risk(),
	}
	for _, sym := range []string{"MNQ", "NQ", "ES", "YM", "RTY"} {
		c, _ := s.Candles(sym)
		files["candles-"+sym+".json"] = c
	}
	if err := os.MkdirAll(*out, 0o755); err != nil {
		log.Fatal(err)
	}
	for name, v := range files {
		b, err := json.Marshal(v)
		if err != nil {
			log.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(*out, name), b, 0o644); err != nil {
			log.Fatal(err)
		}
	}
}
