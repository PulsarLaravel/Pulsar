package seeders

import laravel "go.laravel.com"

var All = []laravel.Seeder{
	{Name: "fleet", Run: seedFleet},
	{Name: "demo-admin", Run: seedDemoAdmin},
	{Name: "showcase", Run: seedShowcase},
}
