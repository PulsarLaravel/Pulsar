import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const seed = readFileSync(join(root, 'docs/fleet-seed.json'), 'utf8')

if (seed.includes('`')) {
    throw new Error('docs/fleet-seed.json must not contain backticks')
}

writeFileSync(
    join(root, 'laravel-go-test/database/seeders/fleet_seed_data.go'),
    `package seeders\n\nconst fleetSeedJSON = \`${seed}\`\n`,
)
