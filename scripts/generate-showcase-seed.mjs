import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { gzipSync } from 'node:zlib'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const fleet = JSON.parse(readFileSync(join(root, 'docs/fleet-seed.json'), 'utf8'))

const DAY = 86_400_000
const ANCHOR = Date.parse(fleet.seed_now)
const HISTORY_DAYS = 240
const FUTURE_DAYS = 60

let state = 20_261_207

function random() {
    state = (state + 0x6d2b79f5) | 0
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state)
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed

    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296
}

function between(low, high) {
    return low + Math.floor(random() * (high - low + 1))
}

function pick(list) {
    return list[Math.floor(random() * list.length)]
}

function chance(probability) {
    return random() < probability
}

function sample(list, count) {
    const pool = [...list]
    const chosen = []
    while (chosen.length < count && pool.length > 0) {
        chosen.push(pool.splice(Math.floor(random() * pool.length), 1)[0])
    }

    return chosen
}

function nextId(rows) {
    return Math.max(0, ...rows.map((row) => row.id)) + 1
}

function iso(time) {
    return new Date(time).toISOString().replace('.000Z', 'Z')
}

const formatters = new Map()

function formatter(timezone) {
    if (!formatters.has(timezone)) {
        formatters.set(timezone, new Intl.DateTimeFormat('en-US', { timeZone: timezone, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' }))
    }

    return formatters.get(timezone)
}

function offsetAt(time, timezone) {
    const parts = Object.fromEntries(
        formatter(timezone)
            .formatToParts(new Date(time))
            .map((part) => [part.type, part.value]),
    )
    const local = Date.UTC(Number(parts.year), Number(parts.month) - 1, Number(parts.day), Number(parts.hour), Number(parts.minute), Number(parts.second))

    return local - time
}

function localTime(day, hour, timezone) {
    const date = new Date(ANCHOR + day * DAY)
    const guess = Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate(), hour, pick([0, 0, 15, 30, 45]))

    return guess - offsetAt(guess - offsetAt(guess, timezone), timezone)
}

const COMPANIES = [
    ['Halcyon Capital', 'Margot Ellery', 'halcyon', [['New York', 'JFK'], ['Boston', 'Logan'], ['Miami', 'Brickell']]],
    ['Meridian Biotech', 'Dr. Felix Okafor', 'meridian', [['San Francisco', 'SFO'], ['San Diego', 'Torrey Pines'], ['Boston', 'Kendall Square']]],
    ['Bluefin Maritime', 'Ingrid Solberg', 'bluefin', [['London', 'Canary Wharf'], ['Rotterdam', 'Maasvlakte'], ['Singapore', 'Marina Bay']]],
    ['Copperleaf Energy', 'Wade Holloway', 'copperleaf', [['Houston', 'IAH'], ['Denver', 'DIA'], ['Calgary', 'YYC']]],
    ['Vantage Aerospace', 'Renata Vasquez', 'vantage', [['Seattle', 'SEA'], ['Toulouse', 'Blagnac'], ['Los Angeles', 'LAX'], ['Wichita', 'ICT']]],
    ['Solstice Media', 'Jonah Pryce', 'solstice', [['Los Angeles', 'Burbank'], ['New York', 'Hudson Yards'], ['London', 'Soho']]],
    ['Ironwood Mining', 'Clara Lindqvist', 'ironwood', [['Perth', 'PER'], ['Johannesburg', 'Sandton'], ['Toronto', 'Pearson']]],
    ['Lumen Analytics', 'Arjun Mehta', 'lumen', [['Austin', 'AUS'], ['Chicago', 'River North'], ['Dublin', 'Docklands']]],
    ['Harbor & Pike', 'Eleanor Vance', 'harborpike', [['New York', 'Midtown'], ['Washington', 'Dulles'], ['Chicago', 'The Loop']]],
    ['Silverline Rail', 'Mateo Ferraro', 'silverline', [['Milan', 'Linate'], ['Paris', 'La Défense'], ['Frankfurt', 'FRA']]],
    ['Aurora Hotels', 'Sofia Andersson', 'aurora', [['Las Vegas', 'Strip'], ['Orlando', 'MCO'], ['Honolulu', 'Waikiki'], ['Cancún', 'Hotel Zone']]],
    ['Quarry Hill Partners', 'Theo Blackwood', 'quarryhill', [['San Francisco', 'Financial District'], ['Palo Alto', 'University Ave'], ['Seattle', 'South Lake Union']]],
]

const CITIES = {
    'New York': ['America/New_York', '+1 212'],
    'Boston': ['America/New_York', '+1 617'],
    'Miami': ['America/New_York', '+1 305'],
    'San Francisco': ['America/Los_Angeles', '+1 415'],
    'San Diego': ['America/Los_Angeles', '+1 619'],
    'London': ['Europe/London', '+44 20'],
    'Rotterdam': ['Europe/Amsterdam', '+31 10'],
    'Singapore': ['Asia/Singapore', '+65 6'],
    'Houston': ['America/Chicago', '+1 713'],
    'Denver': ['America/Denver', '+1 303'],
    'Calgary': ['America/Edmonton', '+1 403'],
    'Seattle': ['America/Los_Angeles', '+1 206'],
    'Toulouse': ['Europe/Paris', '+33 5'],
    'Los Angeles': ['America/Los_Angeles', '+1 310'],
    'Wichita': ['America/Chicago', '+1 316'],
    'Perth': ['Australia/Perth', '+61 8'],
    'Johannesburg': ['Africa/Johannesburg', '+27 11'],
    'Toronto': ['America/Toronto', '+1 416'],
    'Austin': ['America/Chicago', '+1 512'],
    'Chicago': ['America/Chicago', '+1 312'],
    'Dublin': ['Europe/Dublin', '+353 1'],
    'Washington': ['America/New_York', '+1 202'],
    'Milan': ['Europe/Rome', '+39 02'],
    'Paris': ['Europe/Paris', '+33 1'],
    'Frankfurt': ['Europe/Berlin', '+49 69'],
    'Las Vegas': ['America/Los_Angeles', '+1 702'],
    'Orlando': ['America/New_York', '+1 407'],
    'Honolulu': ['Pacific/Honolulu', '+1 808'],
    'Cancún': ['America/Cancun', '+52 998'],
    'Palo Alto': ['America/Los_Angeles', '+1 650'],
    'Atlanta': ['America/New_York', '+1 404'],
    'Philadelphia': ['America/New_York', '+1 215'],
    'Dallas': ['America/Chicago', '+1 214'],
    'Minneapolis': ['America/Chicago', '+1 612'],
    'Nashville': ['America/Chicago', '+1 615'],
    'Phoenix': ['America/Phoenix', '+1 602'],
    'Salt Lake City': ['America/Denver', '+1 801'],
    'Portland': ['America/Los_Angeles', '+1 503'],
    'Vancouver': ['America/Vancouver', '+1 604'],
    'Montreal': ['America/Toronto', '+1 514'],
    'Mexico City': ['America/Mexico_City', '+52 55'],
    'Buenos Aires': ['America/Argentina/Buenos_Aires', '+54 11'],
    'Madrid': ['Europe/Madrid', '+34 91'],
    'Barcelona': ['Europe/Madrid', '+34 93'],
    'Lisbon': ['Europe/Lisbon', '+351 21'],
    'Amsterdam': ['Europe/Amsterdam', '+31 20'],
    'Brussels': ['Europe/Brussels', '+32 2'],
    'Zurich': ['Europe/Zurich', '+41 44'],
    'Vienna': ['Europe/Vienna', '+43 1'],
    'Munich': ['Europe/Berlin', '+49 89'],
    'Berlin': ['Europe/Berlin', '+49 30'],
    'Copenhagen': ['Europe/Copenhagen', '+45 33'],
    'Stockholm': ['Europe/Stockholm', '+46 8'],
    'Oslo': ['Europe/Oslo', '+47 22'],
    'Edinburgh': ['Europe/London', '+44 131'],
    'Manchester': ['Europe/London', '+44 161'],
    'Dubai': ['Asia/Dubai', '+971 4'],
    'Tokyo': ['Asia/Tokyo', '+81 3'],
    'Hong Kong': ['Asia/Hong_Kong', '+852 2'],
    'Seoul': ['Asia/Seoul', '+82 2'],
    'Mumbai': ['Asia/Kolkata', '+91 22'],
    'Sydney': ['Australia/Sydney', '+61 2'],
    'Melbourne': ['Australia/Melbourne', '+61 3'],
    'Auckland': ['Pacific/Auckland', '+64 9'],
    'Cape Town': ['Africa/Johannesburg', '+27 21'],
}

const STREETS = ['Airport Blvd', 'Harbor Dr', 'Commerce St', 'Terminal Rd', 'Market St', 'Park Ave', 'Riverside Dr', 'Kingsway', 'Station Rd', 'Bay St', 'Grand Ave', 'Lakeshore Dr']

const VEHICLES = [
    ['Mercedes-Benz', 'S-Class', 'WDDUG8FB', 'gas', 5],
    ['Mercedes-Benz', 'Maybach S 680', 'W1K6X7KB', 'gas', 4],
    ['Mercedes-Benz', 'EQS', 'W1KCG4EB', 'ev', 5],
    ['Mercedes-Benz', 'V-Class', 'WDF44781', 'diesel', 7],
    ['BMW', '7 Series', 'WBA7U2C0', 'hybrid', 5],
    ['BMW', 'i7', 'WBY53EJ0', 'ev', 5],
    ['BMW', 'X7', 'WBXCW4C0', 'gas', 7],
    ['Audi', 'A8', 'WAU8DAF8', 'diesel', 5],
    ['Audi', 'e-tron GT', 'WAUZZZFW', 'ev', 4],
    ['Cadillac', 'Escalade', '1GYS4KKL', 'gas', 7],
    ['Cadillac', 'Lyriq', '1GYKPMRL', 'ev', 5],
    ['Lincoln', 'Navigator', '5LMJJ3LT', 'gas', 7],
    ['Tesla', 'Model S', '5YJSA1E2', 'ev', 5],
    ['Tesla', 'Model X', '7SAXCBE5', 'ev', 7],
    ['Lexus', 'LS 500h', 'JTHD51FF', 'hybrid', 5],
    ['Lexus', 'LX 600', 'JTJHY7AX', 'gas', 7],
    ['Range Rover', 'Autobiography', 'SALKP9E7', 'hybrid', 5],
    ['Genesis', 'G90', 'KMTF54RE', 'gas', 5],
    ['Porsche', 'Taycan 4S', 'WP0AB2Y1', 'ev', 4],
    ['Rolls-Royce', 'Ghost', 'SCA664S0', 'gas', 5],
    ['Bentley', 'Flying Spur', 'SCBBG6ZG', 'hybrid', 5],
    ['Volvo', 'EX90', 'YV4H6CF0', 'ev', 7],
]

const COLORS = ['#111111', '#1f2937', '#374151', '#6b7280', '#e5e7eb', '#f5f5f5', '#1e3a8a', '#7f1d1d', '#14532d', '#78350f', '#312e81', '#0f766e']

const FIRST_NAMES = ['Adaeze', 'Aiden', 'Amara', 'Anders', 'Aria', 'Bastian', 'Beatriz', 'Caleb', 'Camille', 'Chen', 'Dalia', 'Dmitri', 'Elena', 'Elliot', 'Esme', 'Farah', 'Finn', 'Gabriel', 'Hana', 'Hugo', 'Imani', 'Ines', 'Isaac', 'Jada', 'Jonas', 'Kai', 'Keira', 'Kenji', 'Lars', 'Leila', 'Leon', 'Lucia', 'Malik', 'Maren', 'Mateus', 'Maya', 'Nadia', 'Nikolai', 'Noor', 'Omar', 'Paloma', 'Quinn', 'Rafael', 'Rhea', 'Rowan', 'Saanvi', 'Sami', 'Selin', 'Soren', 'Tariq', 'Thea', 'Uma', 'Valentina', 'Wei', 'Xavier', 'Yara', 'Yusuf', 'Zara', 'Zoe']

const LAST_NAMES = ['Abara', 'Becker', 'Castellanos', 'Dubois', 'Eriksen', 'Fontaine', 'Goldberg', 'Hassan', 'Ivanova', 'Jensen', 'Kowalski', 'Laurent', 'Moreau', 'Nakamura', 'Okonkwo', 'Petrov', 'Quintero', 'Rossi', 'Sato', 'Takahashi', 'Ueda', 'Varga', 'Whitaker', 'Xu', 'Yilmaz', 'Zimmermann', 'Andrade', 'Bianchi', 'Chowdhury', 'Delgado', 'Esposito', 'Fischer', 'Garcia', 'Haddad', 'Iyer', 'Kaur', 'Lindgren', 'Mensah', 'Novak', "O'Neill", 'Park', 'Reyes', 'Schmidt', 'Tanaka', 'Valdez', 'Wagner']

const TITLES = ['CEO', 'CFO', 'COO', 'CTO', 'CMO', 'Chief People Officer', 'General Counsel', 'EVP Sales', 'SVP Operations', 'VP Engineering', 'VP Finance', 'Managing Director', 'Partner', 'Board Member']

const FEATURES = ['Wi-Fi', 'Privacy glass', 'Child seat', 'Massage seats', 'Rear entertainment', 'Champagne cooler', 'Wheelchair access', 'Pet friendly', 'Phone chargers', 'Reading lights', 'Ski rack', 'Panoramic roof']

const LANGUAGES = ['English', 'Spanish', 'French', 'German', 'Italian', 'Portuguese', 'Mandarin', 'Japanese', 'Arabic', 'Hindi', 'Dutch', 'Swedish']

const AIRLINES = ['UA', 'AA', 'DL', 'BA', 'AF', 'LH', 'KL', 'SQ', 'QF', 'AC', 'EK', 'NH']

const VEHICLE_REASONS = [['maintenance', ['Brake service', 'Annual inspection', 'Tyre replacement', 'Software update', 'Windshield repair']], ['cleaning', ['Deep clean', 'Detailing', 'Upholstery shampoo']]]

const DRIVER_REASONS = [['vacation', ['Family trip', 'Annual leave', 'Long weekend']], ['sick', ['Flu', 'Doctor appointment']]]

function person() {
    return `${pick(FIRST_NAMES)} ${pick(LAST_NAMES)}`
}

function slug(text) {
    return text.toLowerCase().normalize('NFD').replace(/[^a-z]+/g, '.').replace(/^\.|\.$/g, '')
}

function phone(prefix) {
    return `${prefix} 555 ${String(between(1000, 9999))}`
}

const COMPANY_COUNT = 50

const NAME_STEMS = ['Northgate', 'Pinecrest', 'Redwood', 'Stonebridge', 'Clearwater', 'Brightwell', 'Summit', 'Oakhaven', 'Falconer', 'Granite', 'Westbrook', 'Evergreen', 'Keystone', 'Sterling', 'Crescent', 'Riverbend', 'Ashford', 'Bayview', 'Cobalt', 'Driftwood', 'Elmstead', 'Foxglove', 'Goldcrest', 'Highmark', 'Juniper', 'Kestrel', 'Larkspur', 'Maplewood', 'Nimbus', 'Orchard', 'Peregrine', 'Quayside', 'Ravenscroft', 'Saltmarsh', 'Tidewater', 'Upland', 'Verity', 'Willowbrook', 'Yarrow', 'Zenith', 'Beacon', 'Cedarline', 'Ember', 'Fairhaven']

const NAME_SECTORS = ['Logistics', 'Health', 'Capital', 'Insurance', 'Pharmaceuticals', 'Engineering', 'Foods', 'Robotics', 'Semiconductors', 'Hospitality', 'Legal', 'Consulting', 'Biotech', 'Shipping', 'Energy', 'Telecom', 'Retail', 'Studios', 'Holdings', 'Partners', 'Software', 'Aviation', 'Realty', 'Wealth Management', 'Labs', 'Motors', 'Systems', 'Advisory', 'Group', 'Ventures']

const AREAS = ['Airport', 'Downtown', 'Central Station', 'Harbourfront', 'Business District', 'Old Town', 'Convention Center', 'Tech Park', 'Riverside', 'Uptown', 'Midtown', 'Waterfront', 'Financial District', 'West End']

function withExtraSites(company) {
    const [name, contact, domain, sites] = company
    const taken = sites.map(([city]) => city)
    const extra = sample(Object.keys(CITIES).filter((city) => !taken.includes(city)), Math.min(between(1, 2), 6 - sites.length))

    return [name, contact, domain, [...sites, ...extra.map((city) => [city, `${city} ${pick(AREAS)}`])]]
}

function generatedCompanies(count) {
    const cities = Object.keys(CITIES)

    return sample(NAME_STEMS, count).map((stem) => [
        `${stem} ${pick(NAME_SECTORS)}`,
        chance(0.15)
            ? `Dr. ${person()}`
            : person(),
        stem.toLowerCase(),
        sample(cities, between(3, 6)).map((city) => [city, `${city} ${pick(AREAS)}`]),
    ])
}

const seed = {
    seed_now: fleet.seed_now,
    opening_hours: fleet.opening_hours,
    companies: [],
    locations: [],
    vehicles: [],
    drivers: [],
    users: [],
    unavailabilities: [],
    reservations: [],
    tags: [],
    media: [],
}

const ids = {
    company: nextId(fleet.companies),
    location: nextId(fleet.locations),
    vehicle: nextId(fleet.vehicles),
    driver: nextId(fleet.drivers),
    user: nextId(fleet.users),
    unavailability: nextId(fleet.unavailabilities),
    reservation: nextId(fleet.reservations),
}

COMPANIES.splice(0, COMPANIES.length, ...COMPANIES.map(withExtraSites), ...generatedCompanies(COMPANY_COUNT - COMPANIES.length))

const busy = new Map()

function isFree(key, starts, ends) {
    return (busy.get(key) ?? []).every(([taken, until]) => ends <= taken || starts >= until)
}

function hold(key, starts, ends) {
    if (!busy.has(key)) {
        busy.set(key, [])
    }
    busy.get(key).push([starts, ends])
}

const usedEmails = new Set(fleet.users.map((user) => user.email).concat(fleet.drivers.map((driver) => driver.email)))

function uniqueEmail(name, domain) {
    let email = `${slug(name)}@${domain}`
    let suffix = 2
    while (usedEmails.has(email)) {
        email = `${slug(name)}${suffix}@${domain}`
        suffix += 1
    }
    usedEmails.add(email)

    return email
}

for (const [name, contact, domain, sites] of COMPANIES) {
    const company = { id: ids.company++, name, primary_contact: contact, phone: phone(CITIES[sites[0][0]][1]), website: `https://${domain}.test` }
    seed.companies.push(company)

    const staff = []
    for (const title of sample(TITLES, between(8, 13))) {
        const fullName = person()
        const user = { id: ids.user++, company_id: company.id, name: fullName, email: uniqueEmail(fullName, `${domain}.test`), title, phone: phone(CITIES[sites[0][0]][1]) }
        seed.users.push(user)
        staff.push(user)
    }

    for (const [city, area] of sites) {
        const [timezone, prefix] = CITIES[city]
        const location = {
            id: ids.location++,
            company_id: company.id,
            name: `${name.split(' ')[0]} ${area} Garage`,
            address: `${between(10, 9800)} ${pick(STREETS)}`,
            city,
            timezone,
            phone: phone(prefix),
            pickup_instructions: chance(0.5)
                ? { en: `Meet your driver at the ${area} arrivals curb, door ${between(1, 9)}.`, fr: `Retrouvez votre chauffeur au trottoir des arrivées de ${area}, porte ${between(1, 9)}.` }
                : {},
        }
        seed.locations.push(location)

        const drivers = []
        for (let count = between(3, 7); count > 0; count -= 1) {
            const fullName = person()
            const driver = {
                id: ids.driver++,
                location_id: location.id,
                name: fullName,
                phone: phone(prefix),
                email: uniqueEmail(fullName, 'drivers.test'),
                license_number: `${city.slice(0, 2).toUpperCase()}-D${between(100, 999)}-${String(ids.driver).padStart(4, '0')}`,
                license_expiry: `${between(2027, 2031)}-${String(between(1, 12)).padStart(2, '0')}-${String(between(1, 28)).padStart(2, '0')}`,
                rating: (between(430, 500) / 100).toFixed(2),
                status: chance(0.9)
                    ? 'active'
                    : 'inactive',
            }
            seed.drivers.push(driver)
            seed.tags.push({ taggable_type: 'driver', taggable_id: driver.id, type: 'languages', names: ['English', ...sample(LANGUAGES.slice(1), between(0, 2))] })
            if (driver.status === 'active') {
                drivers.push(driver)
            }
        }

        for (let count = between(8, 16); count > 0; count -= 1) {
            const [make, model, vinPrefix, fuel, seats] = pick(VEHICLES)
            const vehicle = {
                id: ids.vehicle++,
                location_id: location.id,
                year: between(2023, 2026),
                make,
                model,
                vin: `${vinPrefix}${String(ids.vehicle).padStart(9, '0')}`.slice(0, 17),
                license_plate: `${domain.slice(0, 3).toUpperCase()}-${String(ids.vehicle).padStart(4, '0')}`,
                color: pick(COLORS),
                mileage: 0,
                fuel_type: fuel,
                seats,
                status: 'available',
                notes: chance(0.15)
                    ? pick(['Keep the umbrella in the boot.', 'Prefers premium fuel only.', '## Service history\n\n- Tyres rotated\n- Cabin filter *replaced*', 'Executive favourite. Book early.'])
                    : '',
            }
            seed.vehicles.push(vehicle)
            seed.tags.push({ taggable_type: 'vehicle', taggable_id: vehicle.id, type: 'features', names: sample(FEATURES, between(1, 4)) })

            let odometer = between(1500, 30000)
            let day = -HISTORY_DAYS + between(0, 6)
            while (day < FUTURE_DAYS) {
                if (chance(0.06)) {
                    const [reason, notes] = pick(VEHICLE_REASONS)
                    const starts = ANCHOR + day * DAY - (ANCHOR % DAY)
                    const ends = starts + between(1, 4) * DAY
                    if (isFree(`vehicle:${vehicle.id}`, starts, ends)) {
                        hold(`vehicle:${vehicle.id}`, starts, ends)
                        seed.unavailabilities.push({ id: ids.unavailability++, unavailable_type: 'vehicle', unavailable_id: vehicle.id, starts_at: iso(starts), ends_at: iso(ends), reason, notes: pick(notes) })
                        if (starts <= ANCHOR && ANCHOR < ends) {
                            vehicle.status = 'maintenance'
                        }
                    }
                    day += between(2, 6)
                    continue
                }

                const starts = localTime(day, between(7, 19), timezone)
                const ends = starts + between(1, 6) * DAY + between(-4, 4) * 3_600_000
                if (!isFree(`vehicle:${vehicle.id}`, starts, ends)) {
                    day += 1
                    continue
                }
                const driver = drivers.find((candidate) => chance(0.55) && isFree(`driver:${candidate.id}`, starts, ends))
                hold(`vehicle:${vehicle.id}`, starts, ends)
                if (driver) {
                    hold(`driver:${driver.id}`, starts, ends)
                }

                const status = ends <= ANCHOR
                    ? (chance(0.92)
                        ? 'completed'
                        : 'cancelled')
                    : starts <= ANCHOR
                        ? 'active'
                        : (chance(0.93)
                            ? 'pending'
                            : 'cancelled')
                const distance = between(40, 160) * Math.max(1, Math.round((ends - starts) / DAY))
                const reservation = {
                    id: ids.reservation++,
                    user_id: pick(staff).id,
                    vehicle_id: vehicle.id,
                    driver_id: driver?.id ?? null,
                    starts_at: iso(starts),
                    ends_at: iso(ends),
                    status,
                    flight_number: chance(0.6)
                        ? `${pick(AIRLINES)} ${between(10, 2999)}`
                        : null,
                    check_out_odometer: null,
                    check_in_odometer: null,
                }
                if (status === 'active' || status === 'completed') {
                    reservation.check_out_odometer = odometer
                }
                if (status === 'completed') {
                    odometer += distance
                    reservation.check_in_odometer = odometer
                }
                if (status === 'active') {
                    vehicle.status = 'out'
                }
                seed.reservations.push(reservation)
                day = Math.ceil((ends - ANCHOR) / DAY) + between(3, 16)
            }
            vehicle.mileage = odometer
        }

        for (const driver of drivers) {
            for (let count = between(0, 2); count > 0; count -= 1) {
                const [reason, notes] = pick(DRIVER_REASONS)
                const starts = ANCHOR - (ANCHOR % DAY) + between(-HISTORY_DAYS, FUTURE_DAYS) * DAY
                const ends = starts + between(1, 7) * DAY
                if (!isFree(`driver:${driver.id}`, starts, ends)) {
                    continue
                }
                hold(`driver:${driver.id}`, starts, ends)
                seed.unavailabilities.push({ id: ids.unavailability++, unavailable_type: 'driver', unavailable_id: driver.id, starts_at: iso(starts), ends_at: iso(ends), reason, notes: pick(notes) })
            }
        }
    }
}

seed.reservations.sort((first, second) => first.id - second.id)

const lines = ['{']
const entries = Object.entries(seed)
entries.forEach(([key, value], index) => {
    const comma = index < entries.length - 1
        ? ','
        : ''
    if (!Array.isArray(value) || value.length === 0) {
        lines.push(`  ${JSON.stringify(key)}: ${JSON.stringify(value)}${comma}`)
        return
    }
    lines.push(`  ${JSON.stringify(key)}: [`)
    value.forEach((row, rowIndex) => {
        lines.push(`    ${JSON.stringify(row)}${rowIndex < value.length - 1
            ? ','
            : ''}`)
    })
    lines.push(`  ]${comma}`)
})
lines.push('}')

writeFileSync(join(root, 'docs/showcase-seed.json.gz'), gzipSync(`${lines.join('\n')}\n`, { level: 9 }))
rmSync(join(root, 'docs/showcase-seed.json'), { force: true })

console.log(Object.fromEntries(Object.entries(seed).filter(([, value]) => Array.isArray(value)).map(([key, value]) => [key, value.length])))
