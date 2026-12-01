package app

import (
	"context"
	"net/http"
	"time"

	"moonrise/server/internal/auth"
	"moonrise/server/internal/callouts"
	"moonrise/server/internal/market"
	"moonrise/server/internal/stream"
	"moonrise/server/internal/web"
)

type Config struct {
	WebDir  string
	Origins []string
	Auth    auth.Config
	Tick    time.Duration
	Seed    uint64
}

type App struct {
	cfg      Config
	Auth     *auth.Store
	Market   *market.Mock
	Callouts *callouts.Mock
	Hub      *stream.Hub
	handler  http.Handler
}

func New(cfg Config) *App {
	if cfg.Tick == 0 {
		cfg.Tick = 400 * time.Millisecond
	}
	m := market.NewMock(cfg.Seed)
	a := &App{
		cfg:      cfg,
		Auth:     auth.New(cfg.Auth),
		Market:   m,
		Callouts: callouts.NewMock(cfg.Seed, m, time.Now()),
		Hub:      stream.NewHub(cfg.Origins),
	}
	mux := http.NewServeMux()
	mux.Handle("/api/session", a.Auth)
	mux.HandleFunc("GET /api/snapshot", a.snapshot)
	mux.Handle("GET /api/stream", a.Hub)
	mux.HandleFunc("/api/", func(w http.ResponseWriter, r *http.Request) { http.NotFound(w, r) })
	if cfg.WebDir != "" {
		mux.Handle("/", web.Static(cfg.WebDir))
	}
	a.handler = web.Headers(a.cors(a.Auth.Middleware(mux)))
	return a
}

func (a *App) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	a.handler.ServeHTTP(w, r)
}

func (a *App) allowedOrigin(o string) bool {
	for _, x := range a.cfg.Origins {
		if "http://"+x == o || "https://"+x == o {
			return true
		}
	}
	return false
}

func (a *App) cors(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if o := r.Header.Get("Origin"); o != "" && a.allowedOrigin(o) {
			w.Header().Set("Access-Control-Allow-Origin", o)
			w.Header().Set("Access-Control-Allow-Credentials", "true")
			w.Header().Add("Vary", "Origin")
			if r.Method == http.MethodOptions {
				w.Header().Set("Access-Control-Allow-Methods", "GET, POST, DELETE")
				w.Header().Set("Access-Control-Allow-Headers", "Content-Type")
				w.WriteHeader(http.StatusNoContent)
				return
			}
		}
		next.ServeHTTP(w, r)
	})
}

func (a *App) snapshot(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	body := a.Market.Snapshot()
	if _, ok := auth.FromContext(r.Context()); ok {
		body += a.Callouts.Snapshot()
	}
	_, _ = w.Write([]byte(body))
}

func (a *App) Run(ctx context.Context) {
	tick := time.NewTicker(a.cfg.Tick)
	defer tick.Stop()
	n := 0
	for {
		select {
		case <-ctx.Done():
			return
		case now := <-tick.C:
			a.Hub.Publish(a.Market.Step(), false)
			n++
			if n%23 == 0 {
				a.Hub.Publish(a.Callouts.New(now), true)
			}
		}
	}
}
