package seeders

import laravel "go.laravel.com"

var All = []laravel.Seeder{
	{Name: "fleet", Run: seedFleet},
	{Name: "showcase", Run: seedShowcase},
	{Name: "demo-admin", Run: seedDemoAdmin},
}
