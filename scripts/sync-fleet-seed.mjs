import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const seed = readFileSync(join(root, 'docs/fleet-seed.json'), 'utf8')

if (seed.includes('`')) {
    throw new Error('docs/fleet-seed.json must not contain backticks')
}

writeFileSync(
    join(root, 'pulsar-go-demo/database/seeders/fleet_seed_data.go'),
    `package seeders\n\nconst fleetSeedJSON = \`${seed}\`\n`,
)

cpSync(join(root, 'docs/fleet-media'), join(root, 'pulsar-go-demo/database/seeders/media'), { recursive: true })

cpSync(join(root, 'docs/showcase-seed.json.gz'), join(root, 'pulsar-go-demo/database/seeders/showcase-seed.json.gz'))
rmSync(join(root, 'pulsar-go-demo/database/seeders/showcase-seed.json'), { force: true })
