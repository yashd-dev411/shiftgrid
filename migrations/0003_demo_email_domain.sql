-- Demo accounts seeded before the rename carried a placeholder email domain.
-- Normalise every demo address to the project's domain so existing databases match fresh seeds.
UPDATE employees
SET email = substr(email, 1, instr(email, '@') - 1) || '@shiftgrid.demo'
WHERE email LIKE '%@%.demo' AND email NOT LIKE '%@shiftgrid.demo';
