-- A three-table schema for the `check` fixtures.
CREATE TABLE Customer
(
	Customer_Id          int  NOT NULL ,
	Name                 varchar(50)  NULL ,
	Segment_Code         varchar(5)  NULL ,
	 PRIMARY KEY (Customer_Id ASC)
)

CREATE TABLE Orders
(
	Order_Id             int  NOT NULL ,
	Customer_Id          int  NULL ,
	Amount               decimal(10,2)  NULL ,
	Status_Code          varchar(5)  NULL ,
	Order_Date           datetime  NULL ,
	 PRIMARY KEY (Order_Id ASC),
	 FOREIGN KEY (Customer_Id) REFERENCES Customer(Customer_Id)
)

CREATE TABLE Order_Line
(
	Order_Id             int  NOT NULL ,
	Line_Number          int  NOT NULL ,
	Quantity             int  NULL ,
	 PRIMARY KEY (Order_Id ASC, Line_Number ASC)
)
