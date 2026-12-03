package billing

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"sync"
	"time"

	"moonrise/server/internal/auth"
)

type Plan struct {
	ID         string   `json:"id"`
	Name       string   `json:"name"`
	PriceCents int      `json:"priceCents"`
	Interval   string   `json:"interval"`
	Includes   []string `json:"includes"`
	price      string
}

var Plans = []Plan{
	{
		ID:         "moonrise",
		Name:       "Moonrise",
		PriceCents: 4900,
		Interval:   "month",
		Includes:   []string{"The app on web and desktop", "Live calls from the agent", "MNQ, NQ, ES, YM and RTY, 18:00 to 09:30 ET", "Kill switch and daily loss caps", "Cancel from the app any time"},
	},
}

type Config struct {
	ForSale       bool
	SecretKey     string
	WebhookSecret string
	Prices        map[string]string
	SiteURL       string
	API           string
	Client        *http.Client
	Now           func() time.Time
}

type Entitlement struct {
	Plan     string    `json:"plan"`
	Active   bool      `json:"active"`
	Customer string    `json:"customer"`
	Updated  time.Time `json:"updated"`
}

type Store struct {
	cfg   Config
	mu    sync.Mutex
	ent   map[string]Entitlement
	seen  map[string]time.Time
	limit *auth.Limiter
}

func New(cfg Config) *Store {
	if cfg.Now == nil {
		cfg.Now = time.Now
	}
	if cfg.Client == nil {
		cfg.Client = &http.Client{Timeout: 10 * time.Second}
	}
	if cfg.API == "" {
		cfg.API = "https://api.stripe.com"
	}
	return &Store{cfg: cfg, ent: map[string]Entitlement{}, seen: map[string]time.Time{}, limit: auth.NewLimiter(5, time.Minute, cfg.Now)}
}

func (s *Store) open() bool {
	return s.cfg.ForSale && s.cfg.SecretKey != "" && s.cfg.WebhookSecret != ""
}

func (s *Store) Entitled(user string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.ent[user].Active
}

func (s *Store) Register(mux *http.ServeMux) {
	mux.HandleFunc("GET /api/billing/plans", s.plans)
	mux.HandleFunc("POST /api/billing/checkout", s.checkout)
	mux.HandleFunc("POST /api/billing/webhook", s.webhook)
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func (s *Store) plans(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{"forSale": s.open(), "plans": Plans})
}

func (s *Store) checkout(w http.ResponseWriter, r *http.Request) {
	u, ok := auth.FromContext(r.Context())
	if !ok {
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	if !s.open() {
		writeJSON(w, http.StatusForbidden, map[string]string{"error": "not_for_sale"})
		return
	}
	if !s.limit.Allow(u.Name) {
		w.WriteHeader(http.StatusTooManyRequests)
		return
	}
	var req struct {
		Plan string `json:"plan"`
	}
	b, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 256))
	if err != nil || json.Unmarshal(b, &req) != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	price := s.cfg.Prices[req.Plan]
	if price == "" {
		w.WriteHeader(http.StatusUnprocessableEntity)
		return
	}
	form := url.Values{
		"mode":                              {"subscription"},
		"line_items[0][price]":              {price},
		"line_items[0][quantity]":           {"1"},
		"client_reference_id":               {u.Name},
		"metadata[plan]":                    {req.Plan},
		"subscription_data[metadata][user]": {u.Name},
		"success_url":                       {s.cfg.SiteURL + "/app.html#overview"},
		"cancel_url":                        {s.cfg.SiteURL + "/#pricing"},
	}
	sr, err := http.NewRequestWithContext(r.Context(), http.MethodPost, s.cfg.API+"/v1/checkout/sessions", strings.NewReader(form.Encode()))
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	sr.SetBasicAuth(s.cfg.SecretKey, "")
	sr.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	sr.Header.Set("Idempotency-Key", u.Name+":"+req.Plan+":"+strconv.FormatInt(s.cfg.Now().Unix()/60, 10))
	res, err := s.cfg.Client.Do(sr)
	if err != nil {
		w.WriteHeader(http.StatusBadGateway)
		return
	}
	defer res.Body.Close()
	var out struct {
		URL string `json:"url"`
	}
	if res.StatusCode != http.StatusOK || json.NewDecoder(io.LimitReader(res.Body, 1<<16)).Decode(&out) != nil || !strings.HasPrefix(out.URL, "https://") {
		w.WriteHeader(http.StatusBadGateway)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"url": out.URL})
}

func Verify(payload []byte, header, secret string, now time.Time, tolerance time.Duration) bool {
	var ts int64
	var sigs []string
	for _, part := range strings.Split(header, ",") {
		k, v, ok := strings.Cut(strings.TrimSpace(part), "=")
		if !ok {
			continue
		}
		switch k {
		case "t":
			ts, _ = strconv.ParseInt(v, 10, 64)
		case "v1":
			sigs = append(sigs, v)
		}
	}
	if ts == 0 || len(sigs) == 0 || secret == "" {
		return false
	}
	if d := now.Sub(time.Unix(ts, 0)); d > tolerance || d < -tolerance {
		return false
	}
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(strconv.FormatInt(ts, 10) + "."))
	mac.Write(payload)
	want := mac.Sum(nil)
	for _, s := range sigs {
		got, err := hex.DecodeString(s)
		if err == nil && hmac.Equal(got, want) {
			return true
		}
	}
	return false
}

type event struct {
	ID   string `json:"id"`
	Type string `json:"type"`
	Data struct {
		Object struct {
			ClientReference string            `json:"client_reference_id"`
			Customer        string            `json:"customer"`
			Status          string            `json:"status"`
			Metadata        map[string]string `json:"metadata"`
		} `json:"object"`
	} `json:"data"`
}

func (s *Store) webhook(w http.ResponseWriter, r *http.Request) {
	b, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 1<<16))
	if err != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	if !Verify(b, r.Header.Get("Stripe-Signature"), s.cfg.WebhookSecret, s.cfg.Now(), 5*time.Minute) {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	var ev event
	if json.Unmarshal(b, &ev) != nil || ev.ID == "" {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, dup := s.seen[ev.ID]; dup {
		w.WriteHeader(http.StatusOK)
		return
	}
	s.seen[ev.ID] = s.cfg.Now()
	o := ev.Data.Object
	now := s.cfg.Now()
	switch ev.Type {
	case "checkout.session.completed":
		if o.ClientReference != "" {
			s.ent[o.ClientReference] = Entitlement{Plan: o.Metadata["plan"], Active: true, Customer: o.Customer, Updated: now}
		}
	case "customer.subscription.updated", "customer.subscription.deleted":
		user := o.Metadata["user"]
		if user == "" {
			break
		}
		e := s.ent[user]
		e.Active = ev.Type == "customer.subscription.updated" && (o.Status == "active" || o.Status == "trialing")
		e.Customer = o.Customer
		e.Updated = now
		s.ent[user] = e
	}
	w.WriteHeader(http.StatusOK)
}
