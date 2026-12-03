package auth

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/json"
	"net"
	"net/http"
	"strings"
	"sync"
	"time"
)

const (
	CookieName = "mr_session"
	maxBody    = 1 << 10
)

type User struct {
	Name string `json:"name"`
	Paid bool   `json:"paid"`
}

type session struct {
	user    User
	expires time.Time
}

type Config struct {
	Invites  map[string]string
	TTL      time.Duration
	Secure   bool
	DevLocal bool
	Paid     func(name string) bool
	Now      func() time.Time
}

type Store struct {
	cfg      Config
	mu       sync.Mutex
	sessions map[string]session
	limit    *Limiter
}

func New(cfg Config) *Store {
	if cfg.TTL == 0 {
		cfg.TTL = 7 * 24 * time.Hour
	}
	if cfg.Now == nil {
		cfg.Now = time.Now
	}
	return &Store{cfg: cfg, sessions: map[string]session{}, limit: NewLimiter(5, time.Minute, cfg.Now)}
}

func HashCode(code string) string {
	h := sha256.Sum256([]byte(strings.TrimSpace(code)))
	return base64.RawURLEncoding.EncodeToString(h[:])
}

func newID() (string, error) {
	b := make([]byte, 32)
	if _, err := rand.Read(b); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(b), nil
}

var TrustProxy bool

func ClientIP(r *http.Request) string {
	if TrustProxy {
		if f := strings.TrimSpace(strings.Split(r.Header.Get("X-Forwarded-For"), ",")[0]); f != "" {
			return f
		}
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}

func isLoopback(r *http.Request) bool {
	ip := net.ParseIP(ClientIP(r))
	return ip != nil && ip.IsLoopback()
}

func (s *Store) Lookup(r *http.Request) (User, bool) {
	if c, err := r.Cookie(CookieName); err == nil && len(c.Value) <= 64 {
		s.mu.Lock()
		ss, ok := s.sessions[c.Value]
		if ok && !s.cfg.Now().Before(ss.expires) {
			delete(s.sessions, c.Value)
			ok = false
		}
		s.mu.Unlock()
		if ok {
			return ss.user, true
		}
	}
	if s.cfg.DevLocal && isLoopback(r) {
		return User{Name: "dev", Paid: true}, true
	}
	return User{}, false
}

type ctxKey struct{}

func (s *Store) Middleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if u, ok := s.Lookup(r); ok {
			r = r.WithContext(context.WithValue(r.Context(), ctxKey{}, u))
		}
		next.ServeHTTP(w, r)
	})
}

func WithUser(ctx context.Context, u User) context.Context {
	return context.WithValue(ctx, ctxKey{}, u)
}

func FromContext(ctx context.Context) (User, bool) {
	u, ok := ctx.Value(ctxKey{}).(User)
	return u, ok
}

func (s *Store) cookie(w http.ResponseWriter, value string, maxAge int) {
	http.SetCookie(w, &http.Cookie{
		Name:     CookieName,
		Value:    value,
		Path:     "/",
		MaxAge:   maxAge,
		HttpOnly: true,
		Secure:   s.cfg.Secure,
		SameSite: http.SameSiteLaxMode,
	})
}

func (s *Store) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Cache-Control", "no-store")
	switch r.Method {
	case http.MethodGet:
		u, ok := s.Lookup(r)
		if !ok {
			if _, err := r.Cookie(CookieName); err == nil {
				s.cookie(w, "", -1)
			}
			w.WriteHeader(http.StatusNoContent)
			return
		}
		if !u.Paid && s.cfg.Paid != nil {
			u.Paid = s.cfg.Paid(u.Name)
		}
		writeJSON(w, http.StatusOK, u)
	case http.MethodPost:
		s.signIn(w, r)
	case http.MethodDelete:
		if c, err := r.Cookie(CookieName); err == nil {
			s.mu.Lock()
			delete(s.sessions, c.Value)
			s.mu.Unlock()
		}
		s.cookie(w, "", -1)
		w.WriteHeader(http.StatusNoContent)
	default:
		w.Header().Set("Allow", "GET, POST, DELETE")
		w.WriteHeader(http.StatusMethodNotAllowed)
	}
}

func (s *Store) signIn(w http.ResponseWriter, r *http.Request) {
	if !s.limit.Allow(ClientIP(r)) {
		w.Header().Set("Retry-After", "60")
		w.WriteHeader(http.StatusTooManyRequests)
		return
	}
	var body struct {
		Code string `json:"code"`
	}
	r.Body = http.MaxBytesReader(w, r.Body, maxBody)
	if err := json.NewDecoder(r.Body).Decode(&body); err != nil || body.Code == "" || len(body.Code) > 128 {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	sum := HashCode(body.Code)
	name := ""
	for hash, n := range s.cfg.Invites {
		if subtle.ConstantTimeCompare([]byte(hash), []byte(sum)) == 1 {
			name = n
		}
	}
	if name == "" {
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	id, err := newID()
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	s.mu.Lock()
	s.sessions[id] = session{user: User{Name: name, Paid: true}, expires: s.cfg.Now().Add(s.cfg.TTL)}
	s.mu.Unlock()
	s.cookie(w, id, int(s.cfg.TTL.Seconds()))
	writeJSON(w, http.StatusOK, User{Name: name, Paid: true})
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

type Limiter struct {
	mu     sync.Mutex
	max    int
	window time.Duration
	now    func() time.Time
	hits   map[string][]time.Time
}

func NewLimiter(max int, window time.Duration, now func() time.Time) *Limiter {
	return &Limiter{max: max, window: window, now: now, hits: map[string][]time.Time{}}
}

func (l *Limiter) Allow(key string) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	now := l.now()
	kept := l.hits[key][:0]
	for _, t := range l.hits[key] {
		if now.Sub(t) < l.window {
			kept = append(kept, t)
		}
	}
	if len(kept) >= l.max {
		l.hits[key] = kept
		return false
	}
	l.hits[key] = append(kept, now)
	if len(l.hits) > 10000 {
		for k, v := range l.hits {
			if len(v) == 0 || now.Sub(v[len(v)-1]) >= l.window {
				delete(l.hits, k)
			}
		}
	}
	return true
}

func (s *Store) Issue(w http.ResponseWriter, name string) error {
	id, err := newID()
	if err != nil {
		return err
	}
	s.mu.Lock()
	s.sessions[id] = session{user: User{Name: name}, expires: s.cfg.Now().Add(s.cfg.TTL)}
	s.mu.Unlock()
	s.cookie(w, id, int(s.cfg.TTL.Seconds()))
	return nil
}
