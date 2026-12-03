package main

import (
	"context"
	"crypto/rand"
	"encoding/base64"
	"errors"
	"flag"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"strings"
	"time"

	"moonrise/server/internal/accounts"
	"moonrise/server/internal/app"
	"moonrise/server/internal/auth"
	"moonrise/server/internal/billing"
)

func invites(dev bool) map[string]string {
	out := map[string]string{}
	for _, pair := range strings.Split(os.Getenv("MOONRISE_INVITES"), ",") {
		name, hash, ok := strings.Cut(strings.TrimSpace(pair), ":")
		if ok && name != "" && hash != "" {
			out[hash] = name
		}
	}
	if dev && len(out) == 0 {
		b := make([]byte, 9)
		_, _ = rand.Read(b)
		code := base64.RawURLEncoding.EncodeToString(b)
		out[auth.HashCode(code)] = "dev"
		slog.Info("dev invite code", "code", code)
	}
	return out
}

func main() {
	addr := flag.String("addr", "127.0.0.1:8080", "listen address")
	webDir := flag.String("web", "../apps/web/www", "web build directory")
	origins := flag.String("origins", "", "extra allowed origin hosts, comma separated")
	dev := flag.Bool("dev", false, "local development mode")
	secure := flag.Bool("secure", false, "mark cookies secure")
	flag.Parse()

	host, port, err := net.SplitHostPort(*addr)
	if err != nil {
		slog.Error("bad addr", "err", err)
		os.Exit(2)
	}
	allowed := []string{"tauri.localhost"}
	for _, h := range []string{host, "localhost", "127.0.0.1"} {
		if h != "" && h != "0.0.0.0" {
			allowed = append(allowed, net.JoinHostPort(h, port))
		}
	}
	for _, o := range strings.Split(*origins, ",") {
		if o = strings.TrimSpace(o); o != "" {
			allowed = append(allowed, o)
		}
	}
	if *dev {
		slog.Warn("dev mode: loopback requests are signed in as dev")
	}

	auth.TrustProxy = os.Getenv("MOONRISE_TRUST_PROXY") == "on"
	site := os.Getenv("MOONRISE_SITE_URL")
	if site == "" {
		site = "http://" + *addr
	}
	var mail accounts.Mailer
	if key := os.Getenv("RESEND_API_KEY"); key != "" {
		mail = accounts.Resend{Key: key, From: os.Getenv("MOONRISE_MAIL_FROM")}
	} else if *dev || os.Getenv("MOONRISE_MAIL") == "log" {
		mail = accounts.Log{}
	}
	a, err := app.New(app.Config{
		WebDir:  *webDir,
		Origins: allowed,
		Seed:    uint64(time.Now().UnixNano()),
		Auth:    auth.Config{Invites: invites(*dev), Secure: *secure, DevLocal: *dev},
		Billing: billing.Config{
			ForSale:       os.Getenv("MOONRISE_FOR_SALE") == "on",
			SecretKey:     os.Getenv("STRIPE_SECRET_KEY"),
			WebhookSecret: os.Getenv("STRIPE_WEBHOOK_SECRET"),
			Prices:        map[string]string{"moonrise": os.Getenv("STRIPE_PRICE_MOONRISE")},
			SiteURL:       site,
		},
		Accounts: accounts.Config{Path: os.Getenv("MOONRISE_ACCOUNTS"), Site: site, Mail: mail},
	})
	if err != nil {
		slog.Error("start", "err", err)
		os.Exit(1)
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	go a.Run(ctx)

	srv := &http.Server{
		Addr:              *addr,
		Handler:           a,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       10 * time.Second,
		IdleTimeout:       60 * time.Second,
		MaxHeaderBytes:    16 << 10,
	}
	go func() {
		<-ctx.Done()
		sctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
		defer cancel()
		_ = srv.Shutdown(sctx)
	}()
	slog.Info("listening", "addr", "http://"+*addr)
	if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		slog.Error("server", "err", err)
		os.Exit(1)
	}
}
