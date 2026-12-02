update t set a = null, b = 1 where c = 2;
set @a = null;
select @a = null, @b = 1 from t;
declare @s varchar(10) = null;
create procedure p @x tinyint = null, @y nvarchar(256) = null as select 1;
