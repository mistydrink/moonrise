package accounts

import (
	"bytes"
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"sync"
	"time"

	"moonrise/server/internal/auth"
	"moonrise/server/internal/invites"
)

const (
	confirmTTL  = 48 * time.Hour
	loginTTL    = 15 * time.Minute
	resendGap   = 10 * time.Minute
	maxAccounts = 100000
)

type Mailer interface {
	Send(ctx context.Context, to, subject, text string) error
}

type Account struct {
	Email       string    `json:"email"`
	Plan        string    `json:"plan,omitempty"`
	Created     time.Time `json:"created"`
	Confirmed   time.Time `json:"confirmed,omitempty"`
	ConfirmHash string    `json:"confirmHash,omitempty"`
	ConfirmExp  time.Time `json:"confirmExp,omitempty"`
	LoginHash   string    `json:"loginHash,omitempty"`
	LoginExp    time.Time `json:"loginExp,omitempty"`
	SentAt      time.Time `json:"sentAt,omitempty"`
}

type Config struct {
	Path  string
	Site  string
	Mail  Mailer
	Issue func(w http.ResponseWriter, name string) error
	Now   func() time.Time
}

type Store struct {
	cfg   Config
	mu    sync.Mutex
	acc   map[string]*Account
	ip    *auth.Limiter
	email *auth.Limiter
}

func New(cfg Config) (*Store, error) {
	if cfg.Now == nil {
		cfg.Now = time.Now
	}
	s := &Store{cfg: cfg, acc: map[string]*Account{}, ip: auth.NewLimiter(5, time.Minute, cfg.Now), email: auth.NewLimiter(3, time.Hour, cfg.Now)}
	if cfg.Path == "" {
		return s, nil
	}
	b, err := os.ReadFile(cfg.Path)
	if errors.Is(err, os.ErrNotExist) {
		return s, nil
	}
	if err != nil {
		return nil, err
	}
	var list []*Account
	if err := json.Unmarshal(b, &list); err != nil {
		return nil, err
	}
	for _, a := range list {
		s.acc[a.Email] = a
	}
	return s, nil
}

func (s *Store) save() error {
	if s.cfg.Path == "" {
		return nil
	}
	list := make([]*Account, 0, len(s.acc))
	for _, a := range s.acc {
		list = append(list, a)
	}
	sort.Slice(list, func(i, j int) bool { return list[i].Created.Before(list[j].Created) })
	b, err := json.Marshal(list)
	if err != nil {
		return err
	}
	tmp := s.cfg.Path + ".tmp"
	if err := os.MkdirAll(filepath.Dir(s.cfg.Path), 0o700); err != nil {
		return err
	}
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return err
	}
	return os.Rename(tmp, s.cfg.Path)
}

func token() (string, string, error) {
	b := make([]byte, 32)
	if _, err := rand.Read(b); err != nil {
		return "", "", err
	}
	t := base64.RawURLEncoding.EncodeToString(b)
	return t, hash(t), nil
}

func hash(t string) string {
	h := sha256.Sum256([]byte(t))
	return base64.RawURLEncoding.EncodeToString(h[:])
}

func (s *Store) Register(mux *http.ServeMux) {
	mux.HandleFunc("POST /api/invites", s.request)
	mux.HandleFunc("GET /api/invites/confirm", s.confirm)
	mux.HandleFunc("POST /api/signin", s.signin)
	mux.HandleFunc("GET /api/signin/verify", s.verify)
	mux.HandleFunc("GET /api/account", s.account)
}

func (s *Store) readEmail(w http.ResponseWriter, r *http.Request) (string, string, bool) {
	if !s.ip.Allow(auth.ClientIP(r)) {
		w.Header().Set("Retry-After", "60")
		w.WriteHeader(http.StatusTooManyRequests)
		return "", "", false
	}
	b, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 512))
	if err != nil {
		w.WriteHeader(http.StatusBadRequest)
		return "", "", false
	}
	var req struct {
		Email string `json:"email"`
		Plan  string `json:"plan"`
		Trap  string `json:"company"`
	}
	if json.Unmarshal(b, &req) != nil {
		w.WriteHeader(http.StatusBadRequest)
		return "", "", false
	}
	if req.Trap != "" {
		w.WriteHeader(http.StatusAccepted)
		return "", "", false
	}
	email, ok := invites.Normalize(req.Email)
	if !ok {
		w.WriteHeader(http.StatusUnprocessableEntity)
		return "", "", false
	}
	if !s.email.Allow(email) {
		w.WriteHeader(http.StatusAccepted)
		return "", "", false
	}
	plan := ""
	if req.Plan == "moonrise" {
		plan = req.Plan
	}
	return email, plan, true
}

func (s *Store) send(r *http.Request, to, subject, text string) bool {
	if s.cfg.Mail == nil {
		return false
	}
	ctx, cancel := context.WithTimeout(r.Context(), 10*time.Second)
	defer cancel()
	if err := s.cfg.Mail.Send(ctx, to, subject, text); err != nil {
		slog.Warn("mail failed", "err", err)
		return false
	}
	return true
}

func (s *Store) request(w http.ResponseWriter, r *http.Request) {
	email, plan, ok := s.readEmail(w, r)
	if !ok {
		return
	}
	now := s.cfg.Now()
	s.mu.Lock()
	a := s.acc[email]
	if a == nil {
		if len(s.acc) >= maxAccounts {
			s.mu.Unlock()
			w.WriteHeader(http.StatusServiceUnavailable)
			return
		}
		a = &Account{Email: email, Created: now}
		s.acc[email] = a
	}
	if plan != "" {
		a.Plan = plan
	}
	if !a.Confirmed.IsZero() || now.Sub(a.SentAt) < resendGap {
		_ = s.save()
		s.mu.Unlock()
		w.WriteHeader(http.StatusAccepted)
		return
	}
	t, h, err := token()
	if err != nil {
		s.mu.Unlock()
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	a.ConfirmHash, a.ConfirmExp, a.SentAt = h, now.Add(confirmTTL), now
	err = s.save()
	s.mu.Unlock()
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	link := s.cfg.Site + "/api/invites/confirm?t=" + t
	if !s.send(r, email, "Confirm your place on the Moonrise list", "Confirm your email to hold your place on the Moonrise list:\n\n"+link+"\n\nThe link works for 48 hours. If you didn't ask for this, ignore this email.\n\nMoonrise\n") {
		s.mu.Lock()
		a.SentAt = time.Time{}
		s.mu.Unlock()
		w.WriteHeader(http.StatusServiceUnavailable)
		return
	}
	w.WriteHeader(http.StatusAccepted)
}

func (s *Store) find(field func(*Account) (string, time.Time), t string) *Account {
	if len(t) < 20 || len(t) > 100 {
		return nil
	}
	h := hash(t)
	now := s.cfg.Now()
	for _, a := range s.acc {
		if v, exp := field(a); v != "" && v == h && now.Before(exp) {
			return a
		}
	}
	return nil
}

func (s *Store) confirm(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	a := s.find(func(a *Account) (string, time.Time) { return a.ConfirmHash, a.ConfirmExp }, r.URL.Query().Get("t"))
	if a == nil {
		s.mu.Unlock()
		http.Redirect(w, r, s.cfg.Site+"/signin.html?expired=1", http.StatusSeeOther)
		return
	}
	a.Confirmed, a.ConfirmHash = s.cfg.Now(), ""
	email := a.Email
	err := s.save()
	s.mu.Unlock()
	if err != nil || s.cfg.Issue == nil || s.cfg.Issue(w, email) != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	http.Redirect(w, r, s.cfg.Site+"/account.html", http.StatusSeeOther)
}

func (s *Store) signin(w http.ResponseWriter, r *http.Request) {
	email, _, ok := s.readEmail(w, r)
	if !ok {
		return
	}
	s.mu.Lock()
	a := s.acc[email]
	if a == nil || a.Confirmed.IsZero() {
		s.mu.Unlock()
		if !s.send(r, email, "Sign in to Moonrise", "There's no confirmed Moonrise account for this email yet. Join the list here:\n\n"+s.cfg.Site+"/#access\n\nMoonrise\n") {
			w.WriteHeader(http.StatusServiceUnavailable)
			return
		}
		w.WriteHeader(http.StatusAccepted)
		return
	}
	t, h, err := token()
	if err != nil {
		s.mu.Unlock()
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	a.LoginHash, a.LoginExp = h, s.cfg.Now().Add(loginTTL)
	err = s.save()
	s.mu.Unlock()
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	if !s.send(r, email, "Your Moonrise sign-in link", "Sign in to Moonrise:\n\n"+s.cfg.Site+"/api/signin/verify?t="+t+"\n\nThe link works once, for 15 minutes. If you didn't ask for it, ignore this email.\n\nMoonrise\n") {
		w.WriteHeader(http.StatusServiceUnavailable)
		return
	}
	w.WriteHeader(http.StatusAccepted)
}

func (s *Store) verify(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	a := s.find(func(a *Account) (string, time.Time) { return a.LoginHash, a.LoginExp }, r.URL.Query().Get("t"))
	if a == nil {
		s.mu.Unlock()
		http.Redirect(w, r, s.cfg.Site+"/signin.html?expired=1", http.StatusSeeOther)
		return
	}
	a.LoginHash = ""
	email := a.Email
	err := s.save()
	s.mu.Unlock()
	if err != nil || s.cfg.Issue == nil || s.cfg.Issue(w, email) != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	http.Redirect(w, r, s.cfg.Site+"/account.html", http.StatusSeeOther)
}

func (s *Store) account(w http.ResponseWriter, r *http.Request) {
	u, ok := auth.FromContext(r.Context())
	if !ok {
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	s.mu.Lock()
	a := s.acc[u.Name]
	out := map[string]any{"email": u.Name, "paid": u.Paid}
	if a != nil {
		pos := 1
		for _, o := range s.acc {
			if !o.Confirmed.IsZero() && o.Confirmed.Before(a.Confirmed) {
				pos++
			}
		}
		out["since"] = a.Confirmed.Format("2006-01-02")
		out["position"] = pos
		out["plan"] = a.Plan
	}
	s.mu.Unlock()
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	_ = json.NewEncoder(w).Encode(out)
}

type Resend struct {
	Key    string
	From   string
	Client *http.Client
}

func (m Resend) Send(ctx context.Context, to, subject, text string) error {
	b, _ := json.Marshal(map[string]any{"from": m.From, "to": []string{to}, "subject": subject, "text": text})
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, "https://api.resend.com/emails", bytes.NewReader(b))
	if err != nil {
		return err
	}
	req.Header.Set("Authorization", "Bearer "+m.Key)
	req.Header.Set("Content-Type", "application/json")
	c := m.Client
	if c == nil {
		c = &http.Client{Timeout: 10 * time.Second}
	}
	res, err := c.Do(req)
	if err != nil {
		return err
	}
	defer res.Body.Close()
	if res.StatusCode/100 != 2 {
		return errors.New("resend: " + res.Status)
	}
	return nil
}

type Log struct{}

func (Log) Send(_ context.Context, to, subject, text string) error {
	slog.Info("mail", "to", to, "subject", subject, "body", text)
	return nil
}
