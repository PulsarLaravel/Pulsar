import json
import re
import sqlite3
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
go = sqlite3.connect(root / 'laravel-go-test/storage/database.sqlite')
rust = sqlite3.connect(root / 'laravel-rust-test/storage/app/database.sqlite')

columns = {
    'companies': 'id,name,primary_contact,phone,website',
    'locations': 'id,company_id,name,address,city,timezone,phone,opening_hours',
    'cars': 'id,location_id,year,make,model,vin,license_plate,color,mileage,fuel_type,seats,status',
    'drivers': 'id,location_id,name,phone,email,license_number,license_expiry,rating,status',
    'users': 'id,company_id,name,email,is_admin,title,phone',
    'reservations': 'id,user_id,car_id,driver_id,starts_at,ends_at,status,flight_number,check_out_at,'
    'check_out_odometer,check_out_fuel,check_in_at,check_in_odometer,check_in_fuel',
    'unavailabilities': 'id,unavailable_type,unavailable_id,starts_at,ends_at,reason,notes',
}


def normalize(value):
    if not isinstance(value, str):
        return value
    if value.startswith('{'):
        return json.dumps(json.loads(value), sort_keys=True)
    timestamp = re.fullmatch(r'(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d:\d\d)(\+00:00)?', value)
    if timestamp:
        return f'{timestamp.group(1)} {timestamp.group(2)}'
    return value


mismatched = []
for table, selected in columns.items():
    query = f'select {selected} from {table} order by id'
    go_rows = [tuple(map(normalize, row)) for row in go.execute(query)]
    rust_rows = [tuple(map(normalize, row)) for row in rust.execute(query)]
    print(f'{table}: {len(go_rows)} rows', 'identical' if go_rows == rust_rows else 'DIFFERENT')
    if go_rows != rust_rows:
        mismatched.append(table)

sys.exit(1 if mismatched else 0)
