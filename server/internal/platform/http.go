package platform

import (
	"encoding/json"
	"net/http"

	"moonrise/server/internal/auth"
)

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	_ = json.NewEncoder(w).Encode(v)
}

func (s *Store) authed(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if _, ok := auth.FromContext(r.Context()); !ok {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
		next(w, r)
	}
}

func (s *Store) Register(mux *http.ServeMux) {
	mux.HandleFunc("GET /api/public/figures", func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Figures()) })
	mux.HandleFunc("GET /api/v1/overview", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Overview()) }))
	mux.HandleFunc("GET /api/v1/trades", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Trades()) }))
	mux.HandleFunc("GET /api/v1/backtests", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Backtests()) }))
	mux.HandleFunc("GET /api/v1/scanner", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Scanner()) }))
	mux.HandleFunc("GET /api/v1/learning", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Learning()) }))
	mux.HandleFunc("GET /api/v1/risk", s.authed(func(w http.ResponseWriter, r *http.Request) { writeJSON(w, s.Risk()) }))
	mux.HandleFunc("GET /api/v1/candles/{sym}", s.authed(func(w http.ResponseWriter, r *http.Request) {
		c, ok := s.Candles(r.PathValue("sym"))
		if !ok {
			http.NotFound(w, r)
			return
		}
		writeJSON(w, c)
	}))
	mux.HandleFunc("POST /api/v1/kill", s.authed(s.postKill))
}

func (s *Store) postKill(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Engaged bool   `json:"engaged"`
		Confirm string `json:"confirm"`
	}
	r.Body = http.MaxBytesReader(w, r.Body, 256)
	if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	if !body.Engaged && body.Confirm != "RELEASE" {
		w.WriteHeader(http.StatusUnprocessableEntity)
		return
	}
	s.SetKill(body.Engaged)
	writeJSON(w, map[string]bool{"kill": s.Kill()})
}

type Figures struct {
	Strategy string    `json:"strategy"`
	Frame    string    `json:"frame"`
	Backtest Stat      `json:"backtest"`
	MaxDDR   float64   `json:"maxDdR"`
	Equity   []float64 `json:"equity"`
	Closed   int       `json:"forwardClosed"`
	Target   int       `json:"forwardTarget"`
}

func (s *Store) Figures() Figures {
	o := s.Overview()
	return Figures{Strategy: o.Strategy, Frame: "MNQ 1h, 2y", Backtest: o.Backtest, MaxDDR: o.MaxDDR, Equity: o.Equity, Closed: o.Forward.Closed, Target: o.Forward.Target}
}
