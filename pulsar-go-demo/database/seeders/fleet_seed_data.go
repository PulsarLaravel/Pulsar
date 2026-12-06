package seeders

const fleetSeedJSON = `{
  "seed_now": "2026-12-07T09:00:00Z",
  "opening_hours": {"monday": ["06:00-23:00"], "tuesday": ["06:00-23:00"], "wednesday": ["06:00-23:00"], "thursday": ["06:00-23:00"], "friday": ["06:00-23:00"], "saturday": ["06:00-23:00"], "sunday": ["06:00-23:00"]},
  "companies": [
    {"id": 1, "name": "Acme Holdings", "primary_contact": "Dana Whitfield", "phone": "+1 312 555 0100", "website": "https://acme.test"},
    {"id": 2, "name": "Globex Corporation", "primary_contact": "Hank Scorpio", "phone": "+1 212 555 0200", "website": "https://globex.test"},
    {"id": 3, "name": "Initech Partners", "primary_contact": "Bill Lumbergh", "phone": "+1 303 555 0300", "website": "https://initech.test"}
  ],
  "locations": [
    {"id": 1, "company_id": 1, "name": "Acme O'Hare Garage", "address": "10000 W Balmoral Ave", "city": "Chicago", "timezone": "America/Chicago", "phone": "+1 312 555 0110", "pickup_instructions": {"en": "Meet your driver at door 5E, arrivals level.", "fr": "Retrouvez votre chauffeur à la porte 5E, niveau des arrivées."}},
    {"id": 2, "company_id": 1, "name": "Acme Loop Garage", "address": "200 W Madison St", "city": "Chicago", "timezone": "America/Chicago", "phone": "+1 312 555 0120"},
    {"id": 3, "company_id": 1, "name": "Acme JFK Garage", "address": "150-10 135th Ave", "city": "New York", "timezone": "America/New_York", "phone": "+1 212 555 0130"},
    {"id": 4, "company_id": 2, "name": "Globex Midtown Garage", "address": "350 W 42nd St", "city": "New York", "timezone": "America/New_York", "phone": "+1 212 555 0210"},
    {"id": 5, "company_id": 2, "name": "Globex Heathrow Garage", "address": "Northern Perimeter Rd", "city": "London", "timezone": "Europe/London", "phone": "+44 20 5550 0220"},
    {"id": 6, "company_id": 2, "name": "Globex LAX Garage", "address": "6225 W Century Blvd", "city": "Los Angeles", "timezone": "America/Los_Angeles", "phone": "+1 310 555 0230"},
    {"id": 7, "company_id": 3, "name": "Initech Denver Garage", "address": "8500 Peña Blvd", "city": "Denver", "timezone": "America/Denver", "phone": "+1 303 555 0310"},
    {"id": 8, "company_id": 3, "name": "Initech LAX Garage", "address": "5959 W Century Blvd", "city": "Los Angeles", "timezone": "America/Los_Angeles", "phone": "+1 310 555 0320"}
  ],
  "vehicles": [
    {"id": 1, "location_id": 1, "year": 2026, "make": "Mercedes-Benz", "model": "S-Class", "vin": "WDDUG8FB1LA000001", "license_plate": "FLT-0001", "color": "#111111", "mileage": 8250, "fuel_type": "gas", "seats": 5, "status": "available", "notes": "## Service history\n\nOil changed **Nov 2026**.\n\n- Tyres rotated\n- Wipers *replaced*"},
    {"id": 2, "location_id": 1, "year": 2025, "make": "Cadillac", "model": "Escalade", "vin": "1GYS4KKL0LR000002", "license_plate": "FLT-0002", "color": "#1f2937", "mileage": 21400, "fuel_type": "gas", "seats": 7, "status": "out", "notes": "Keep the child seat in the boot."},
    {"id": 3, "location_id": 2, "year": 2026, "make": "Tesla", "model": "Model S", "vin": "5YJSA1E2XLF000003", "license_plate": "FLT-0003", "color": "#f5f5f5", "mileage": 5600, "fuel_type": "ev", "seats": 5, "status": "available"},
    {"id": 4, "location_id": 3, "year": 2025, "make": "BMW", "model": "7 Series", "vin": "WBA7U2C00LG000004", "license_plate": "FLT-0004", "color": "#1e3a8a", "mileage": 17300, "fuel_type": "hybrid", "seats": 5, "status": "maintenance"},
    {"id": 5, "location_id": 3, "year": 2025, "make": "Mercedes-Benz", "model": "S-Class", "vin": "WDDUG8FB1LA000005", "license_plate": "FLT-0005", "color": "#6b7280", "mileage": 19950, "fuel_type": "gas", "seats": 5, "status": "available"},
    {"id": 6, "location_id": 4, "year": 2026, "make": "Cadillac", "model": "Escalade", "vin": "1GYS4KKL0LR000006", "license_plate": "FLT-0006", "color": "#111111", "mileage": 9800, "fuel_type": "gas", "seats": 7, "status": "out"},
    {"id": 7, "location_id": 4, "year": 2026, "make": "Audi", "model": "A8", "vin": "WAU8DAF80LN000007", "license_plate": "FLT-0007", "color": "#7f1d1d", "mileage": 4100, "fuel_type": "diesel", "seats": 5, "status": "available"},
    {"id": 8, "location_id": 5, "year": 2026, "make": "BMW", "model": "7 Series", "vin": "WBA7U2C00LG000008", "license_plate": "FLT-0008", "color": "#f5f5f5", "mileage": 7700, "fuel_type": "hybrid", "seats": 5, "status": "available"},
    {"id": 9, "location_id": 6, "year": 2025, "make": "Tesla", "model": "Model S", "vin": "5YJSA1E2XLF000009", "license_plate": "FLT-0009", "color": "#b91c1c", "mileage": 15200, "fuel_type": "ev", "seats": 5, "status": "available"},
    {"id": 10, "location_id": 7, "year": 2025, "make": "Cadillac", "model": "Escalade", "vin": "1GYS4KKL0LR000010", "license_plate": "FLT-0010", "color": "#374151", "mileage": 26800, "fuel_type": "gas", "seats": 7, "status": "out"},
    {"id": 11, "location_id": 8, "year": 2026, "make": "Mercedes-Benz", "model": "S-Class", "vin": "WDDUG8FB1LA000011", "license_plate": "FLT-0011", "color": "#111111", "mileage": 6400, "fuel_type": "gas", "seats": 5, "status": "available"},
    {"id": 12, "location_id": 8, "year": 2025, "make": "Audi", "model": "A8", "vin": "WAU8DAF80LN000012", "license_plate": "FLT-0012", "color": "#e5e7eb", "mileage": 18900, "fuel_type": "diesel", "seats": 5, "status": "out"}
  ],
  "drivers": [
    {"id": 1, "location_id": 1, "name": "Marcus Bell", "phone": "+1 312 555 0141", "email": "marcus.bell@drivers.test", "license_number": "IL-D400-1001", "license_expiry": "2028-04-30", "rating": "4.92", "status": "active"},
    {"id": 2, "location_id": 1, "name": "Priya Shah", "phone": "+1 312 555 0142", "email": "priya.shah@drivers.test", "license_number": "IL-D400-1002", "license_expiry": "2029-09-15", "rating": "4.88", "status": "active"},
    {"id": 3, "location_id": 3, "name": "Tomás Rivera", "phone": "+1 212 555 0143", "email": "tomas.rivera@drivers.test", "license_number": "NY-D500-2003", "license_expiry": "2027-01-20", "rating": "4.75", "status": "active"},
    {"id": 4, "location_id": 4, "name": "Grace Kim", "phone": "+1 212 555 0244", "email": "grace.kim@drivers.test", "license_number": "NY-D500-2004", "license_expiry": "2028-11-02", "rating": "4.97", "status": "active"},
    {"id": 5, "location_id": 5, "name": "Oliver Hughes", "phone": "+44 20 5550 0245", "email": "oliver.hughes@drivers.test", "license_number": "UK-HUGHE-805", "license_expiry": "2030-06-01", "rating": "4.81", "status": "active"},
    {"id": 6, "location_id": 7, "name": "Sofia Novak", "phone": "+1 303 555 0346", "email": "sofia.novak@drivers.test", "license_number": "CO-D700-3006", "license_expiry": "2028-02-14", "rating": "4.90", "status": "active"}
  ],
  "users": [
    {"id": 1, "company_id": null, "name": "Ada Admin", "email": "admin@fleet.test", "title": "Super Admin", "phone": ""},
    {"id": 2, "company_id": 1, "name": "Casey Coordinator", "email": "coordinator@acme.test", "title": "Fleet Coordinator", "phone": "+1 312 555 0199"},
    {"id": 3, "company_id": 1, "name": "Jane Cooper", "email": "jane@acme.test", "title": "CEO", "phone": "+1 312 555 0101"},
    {"id": 4, "company_id": 1, "name": "Robert Fox", "email": "robert@acme.test", "title": "CFO", "phone": "+1 312 555 0102"},
    {"id": 5, "company_id": 1, "name": "Leslie Alexander", "email": "leslie@acme.test", "title": "COO", "phone": "+1 312 555 0103"},
    {"id": 6, "company_id": 2, "name": "Jacob Jones", "email": "jacob@globex.test", "title": "CEO", "phone": "+1 212 555 0201"},
    {"id": 7, "company_id": 2, "name": "Kristin Watson", "email": "kristin@globex.test", "title": "CFO", "phone": "+1 212 555 0202"},
    {"id": 8, "company_id": 2, "name": "Cody Fisher", "email": "cody@globex.test", "title": "CTO", "phone": "+1 212 555 0203"},
    {"id": 9, "company_id": 3, "name": "Esther Howard", "email": "esther@initech.test", "title": "CEO", "phone": "+1 303 555 0301"},
    {"id": 10, "company_id": 3, "name": "Cameron Williamson", "email": "cameron@initech.test", "title": "CFO", "phone": "+1 303 555 0302"},
    {"id": 11, "company_id": 3, "name": "Brooklyn Simmons", "email": "brooklyn@initech.test", "title": "CMO", "phone": "+1 303 555 0303"}
  ],
  "unavailabilities": [
    {"id": 1, "unavailable_type": "vehicle", "unavailable_id": 4, "starts_at": "2026-12-06T00:00:00Z", "ends_at": "2026-12-09T00:00:00Z", "reason": "maintenance", "notes": "Brake service"},
    {"id": 2, "unavailable_type": "vehicle", "unavailable_id": 9, "starts_at": "2026-12-10T00:00:00Z", "ends_at": "2026-12-11T00:00:00Z", "reason": "cleaning", "notes": "Interior detail"},
    {"id": 3, "unavailable_type": "driver", "unavailable_id": 2, "starts_at": "2026-12-14T00:00:00Z", "ends_at": "2026-12-21T00:00:00Z", "reason": "vacation", "notes": ""},
    {"id": 4, "unavailable_type": "driver", "unavailable_id": 5, "starts_at": "2026-12-07T00:00:00Z", "ends_at": "2026-12-08T00:00:00Z", "reason": "sick", "notes": ""},
    {"id": 5, "unavailable_type": "vehicle", "unavailable_id": 12, "starts_at": "2026-12-15T00:00:00Z", "ends_at": "2026-12-18T00:00:00Z", "reason": "maintenance", "notes": "Tire rotation"}
  ],
  "reservations": [
    {"id": 1, "user_id": 3, "vehicle_id": 1, "driver_id": 1, "starts_at": "2026-11-02T15:00:00Z", "ends_at": "2026-11-05T15:00:00Z", "status": "completed", "flight_number": "UA 1501", "check_out_odometer": 7600, "check_in_odometer": 7850},
    {"id": 2, "user_id": 4, "vehicle_id": 3, "driver_id": null, "starts_at": "2026-11-09T15:00:00Z", "ends_at": "2026-11-11T15:00:00Z", "status": "completed", "flight_number": null, "check_out_odometer": 5200, "check_in_odometer": 5450},
    {"id": 3, "user_id": 6, "vehicle_id": 6, "driver_id": 4, "starts_at": "2026-11-10T15:00:00Z", "ends_at": "2026-11-12T15:00:00Z", "status": "completed", "flight_number": "AA 2210", "check_out_odometer": 9300, "check_in_odometer": 9520},
    {"id": 4, "user_id": 9, "vehicle_id": 10, "driver_id": 6, "starts_at": "2026-11-16T15:00:00Z", "ends_at": "2026-11-18T15:00:00Z", "status": "completed", "flight_number": "WN 318", "check_out_odometer": 26200, "check_in_odometer": 26400},
    {"id": 5, "user_id": 7, "vehicle_id": 8, "driver_id": 5, "starts_at": "2026-11-20T15:00:00Z", "ends_at": "2026-11-23T15:00:00Z", "status": "completed", "flight_number": "BA 286", "check_out_odometer": 7300, "check_in_odometer": 7700},
    {"id": 6, "user_id": 10, "vehicle_id": 11, "driver_id": null, "starts_at": "2026-11-23T15:00:00Z", "ends_at": "2026-11-25T15:00:00Z", "status": "completed", "flight_number": null, "check_out_odometer": 6100, "check_in_odometer": 6400},
    {"id": 7, "user_id": 5, "vehicle_id": 2, "driver_id": null, "starts_at": "2026-11-25T15:00:00Z", "ends_at": "2026-11-27T15:00:00Z", "status": "cancelled", "flight_number": null},
    {"id": 8, "user_id": 8, "vehicle_id": 7, "driver_id": null, "starts_at": "2026-12-14T15:00:00Z", "ends_at": "2026-12-16T15:00:00Z", "status": "cancelled", "flight_number": null},
    {"id": 9, "user_id": 3, "vehicle_id": 2, "driver_id": 2, "starts_at": "2026-12-06T15:00:00Z", "ends_at": "2026-12-09T15:00:00Z", "status": "active", "flight_number": "UA 1502", "check_out_odometer": 21400},
    {"id": 10, "user_id": 6, "vehicle_id": 6, "driver_id": null, "starts_at": "2026-12-05T15:00:00Z", "ends_at": "2026-12-08T15:00:00Z", "status": "active", "flight_number": null, "check_out_odometer": 9800},
    {"id": 11, "user_id": 9, "vehicle_id": 10, "driver_id": 6, "starts_at": "2026-12-06T15:00:00Z", "ends_at": "2026-12-08T15:00:00Z", "status": "active", "flight_number": "WN 320", "check_out_odometer": 26800},
    {"id": 12, "user_id": 11, "vehicle_id": 12, "driver_id": null, "starts_at": "2026-12-03T15:00:00Z", "ends_at": "2026-12-06T15:00:00Z", "status": "active", "flight_number": null, "check_out_odometer": 18900},
    {"id": 13, "user_id": 4, "vehicle_id": 1, "driver_id": 1, "starts_at": "2026-12-08T15:00:00Z", "ends_at": "2026-12-10T15:00:00Z", "status": "pending", "flight_number": "UA 1234"},
    {"id": 14, "user_id": 5, "vehicle_id": 3, "driver_id": null, "starts_at": "2026-12-09T15:00:00Z", "ends_at": "2026-12-11T15:00:00Z", "status": "pending", "flight_number": null},
    {"id": 15, "user_id": 7, "vehicle_id": 8, "driver_id": 5, "starts_at": "2026-12-10T15:00:00Z", "ends_at": "2026-12-12T15:00:00Z", "status": "pending", "flight_number": "BA 117"},
    {"id": 16, "user_id": 8, "vehicle_id": 7, "driver_id": 4, "starts_at": "2026-12-11T15:00:00Z", "ends_at": "2026-12-13T15:00:00Z", "status": "pending", "flight_number": "AA 100"},
    {"id": 17, "user_id": 10, "vehicle_id": 11, "driver_id": null, "starts_at": "2026-12-14T15:00:00Z", "ends_at": "2026-12-16T15:00:00Z", "status": "pending", "flight_number": null},
    {"id": 18, "user_id": 3, "vehicle_id": 5, "driver_id": 3, "starts_at": "2026-12-15T15:00:00Z", "ends_at": "2026-12-17T15:00:00Z", "status": "pending", "flight_number": "DL 400"},
    {"id": 19, "user_id": 6, "vehicle_id": 9, "driver_id": null, "starts_at": "2026-12-12T15:00:00Z", "ends_at": "2026-12-14T15:00:00Z", "status": "pending", "flight_number": null},
    {"id": 20, "user_id": 4, "vehicle_id": 4, "driver_id": null, "starts_at": "2026-12-10T15:00:00Z", "ends_at": "2026-12-12T15:00:00Z", "status": "pending", "flight_number": null}
  ],
  "tags": [
    {"taggable_type": "vehicle", "taggable_id": 1, "type": "features", "names": ["Wi-Fi", "Privacy glass"]},
    {"taggable_type": "vehicle", "taggable_id": 2, "type": "features", "names": ["Wi-Fi", "Child seat"]},
    {"taggable_type": "vehicle", "taggable_id": 6, "type": "features", "names": ["Wi-Fi", "Massage seats"]},
    {"taggable_type": "driver", "taggable_id": 1, "type": "languages", "names": ["English", "Spanish"]},
    {"taggable_type": "driver", "taggable_id": 2, "type": "languages", "names": ["English", "French"]}
  ],
  "media": [
    {"model_type": "company", "model_id": 1, "collection": "logo", "file": "acme-logo.png"},
    {"model_type": "vehicle", "model_id": 1, "collection": "photos", "file": "vehicle-1-front.jpg"},
    {"model_type": "vehicle", "model_id": 1, "collection": "registration", "file": "vehicle-1-registration.pdf"}
  ]
}
`
