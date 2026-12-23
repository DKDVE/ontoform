-- Fixture for spec 02, plan decision P5: whitespace-only fields are empty. No table has a
-- primary key, so the whole-key rule never applies.
CREATE TABLE W_One
(
	Row_No int NULL ,
	Code varchar(5) NULL
)

CREATE TABLE W_Two
(
	Row_No int NULL ,
	Code varchar(5) NULL
)

CREATE TABLE W_Three
(
	Row_No int NULL ,
	Code varchar(5) NULL
)

CREATE TABLE W_Four
(
	Row_No int NULL ,
	Code varchar(5) NULL
)

CREATE TABLE W_Five
(
	Row_No int NULL ,
	Code varchar(5) NULL
)
