package panel

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"strings"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/model"
)

type SearchedGroup struct {
	ID   int64
	Name string
}

type searchedMembership struct {
	Role string
}

type searchedMember struct {
	SearchedGroup
	Join searchedMembership `model:"join"`
}

type searchedOrder struct {
	ID   int64
	Name string
}

func (searchedOrder) TableName() string { return "order" }

func TestTableOfNamesTheModelsTable(t *testing.T) {
	for name, check := range map[string]struct {
		got, want string
	}{
		"named after the type":       {tableOf[SearchedGroup](), "searched_groups"},
		"a TableName method":         {tableOf[searchedOrder](), "order"},
		"a join row's related model": {tableOf[searchedMember](), "searched_groups"},
	} {
		if check.got != check.want {
			t.Errorf("%s: tableOf = %q, want %q", name, check.got, check.want)
		}
	}
}

func TestTheSearchConditionEscapesWithABang(t *testing.T) {
	if got, want := escapeLike(`50% of a_b! c\d`), `50!% of a!_b!! c\d`; got != want {
		t.Errorf("escapeLike = %q, want %q", got, want)
	}
	if got, want := likeCondition(`"order"."name"`), `LOWER("order"."name") LIKE LOWER(?) ESCAPE '!'`; got != want {
		t.Errorf("likeCondition = %q, want %q", got, want)
	}
}

// offline is a database driver that compiles SQL for its dialect and never
// connects, so a test needs no server.
type offline struct{ dialect db.Dialect }

func (offline) Schemes() []string { return []string{"offline"} }

func (o offline) Open(db.Config) (*sql.DB, db.Dialect, error) {
	return sql.OpenDB(offline{}), o.dialect, nil
}

func (offline) Failure(error) db.Failure { return db.OtherFailure }

func (offline) Code(error) string { return "" }

func (offline) Connect(context.Context) (driver.Conn, error) {
	return nil, errors.New("offline: no database")
}

func (offline) Driver() driver.Driver { return nil }

func openOffline(t *testing.T, dialect db.Dialect) *db.DB {
	t.Helper()
	conn, err := db.Open(db.Config{URL: "offline:" + dialect.String()}, offline{dialect})
	if err != nil {
		t.Fatal(err)
	}

	return conn
}

// A scope may move the query to a connection that quotes differently, so the
// search quotes its columns for the connection the query runs on, not the
// request's.
func TestTheSearchQuotesForTheQuerysOwnConnection(t *testing.T) {
	request := openOffline(t, db.SQLite)
	reporting := openOffline(t, db.MySQL)
	ctx := request.Context(context.Background())
	res := Resource[searchedOrder, struct{}]{Fields: []Field{Text("Name", "name").Searchable()}}

	for name, check := range map[string]struct {
		query *model.Builder[searchedOrder]
		want  string
	}{
		"the request's connection": {model.Query[searchedOrder](), `LOWER("pulsar_search"."name") LIKE LOWER(?) ESCAPE '!'`},
		"a scope's own connection": {model.Query[searchedOrder]().On(reporting), "LOWER(`pulsar_search`.`name`) LIKE LOWER(?) ESCAPE '!'"},
	} {
		sql, args, err := res.searched(check.query, "a_b").ToSQL(ctx)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if !strings.Contains(sql, check.want) {
			t.Errorf("%s: sql = %s, want it to hold %s", name, sql, check.want)
		}
		if len(args) != 1 || args[0] != "%a!_b%" {
			t.Errorf("%s: args = %v, want the escaped pattern", name, args)
		}
	}
}

// The search is a correlated EXISTS on the row's own id, so the database looks
// each row up by its primary key instead of scanning the whole table, and the
// scope, a relation's foreign key and a lens still narrow the outer query.
func TestTheSearchIsCorrelatedWithTheRow(t *testing.T) {
	conn := openOffline(t, db.SQLite)
	ctx := conn.Context(context.Background())
	res := Resource[searchedOrder, struct{}]{Fields: []Field{
		Text("Name", "name").Searchable(),
		Text("Code", "code").Searchable(),
	}}

	sql, args, err := res.searched(model.Query[searchedOrder](), "a").ToSQL(ctx)
	if err != nil {
		t.Fatal(err)
	}
	want := `exists (select 1 from "order" as "pulsar_search" where "pulsar_search"."id" = "order"."id" and ` +
		`((LOWER("pulsar_search"."name") LIKE LOWER(?) ESCAPE '!') or (LOWER("pulsar_search"."code") LIKE LOWER(?) ESCAPE '!')))`
	if !strings.Contains(sql, want) {
		t.Errorf("sql = %s, want it to hold %s", sql, want)
	}
	if strings.Contains(sql, " in (") {
		t.Errorf("sql = %s, want no IN subquery", sql)
	}
	if len(args) != 2 {
		t.Errorf("args = %v, want one pattern per column", args)
	}
}
