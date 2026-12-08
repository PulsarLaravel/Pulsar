package panel

import "testing"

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

type searchedOrder struct{ ID int64 }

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
