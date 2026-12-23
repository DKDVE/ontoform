-- Fixture for spec 02 (extract): lower-case types, a composite primary key, a table
-- without a primary key, and the columns of AC18.
CREATE TABLE Ticket_Log
(
	Log_Id int NOT NULL ,
	Status_Code varchar(5) NULL ,
	Wide_Code varchar(10) NULL ,
	Wider_Code varchar(10) NULL ,
	Ref_Number varchar(20) NULL ,
	Blank_Note varchar(50) NULL ,
	Level_Num int NULL ,
	PRIMARY KEY (Log_Id ASC)
)

CREATE TABLE Agent
(
	Agent_Ref varchar(10) NOT NULL ,
	Agent_Level int NULL ,
	PRIMARY KEY (Agent_Ref ASC)
)

CREATE TABLE Visit
(
	Visit_Site char(6) NOT NULL ,
	Visit_No int NOT NULL ,
	Agent_Ref varchar(10) NULL ,
	PRIMARY KEY (Visit_Site ASC, Visit_No ASC),
	FOREIGN KEY (Agent_Ref) REFERENCES Agent(Agent_Ref)
)

CREATE TABLE Note_Item
(
	Note_Text varchar(100) NULL ,
	Visit_No int NULL
)

CREATE TABLE Sales_Order
(
	Ord_Id int NOT NULL ,
	Ord_Ship_Dt date NULL ,
	Ord_Status varchar(10) NULL ,
	PRIMARY KEY (Ord_Id ASC)
)

CREATE TABLE Sales_Line
(
	Line_Id int NOT NULL ,
	Ord_Id int NULL ,
	Line_Qty int NULL ,
	PRIMARY KEY (Line_Id ASC)
)
