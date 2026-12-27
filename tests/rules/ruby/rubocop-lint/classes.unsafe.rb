class A < Exception; end
class B < StandardError
  def initialize(msg)
    super(msg)
  end
  def foo=(_v)
    return
  end
  def bar(a, b = 1)
    super
  end
  def ==(_other)
    return 1
  end
  def []=(_k, v)
    return
  end
  def initialize_copy(_o)
    return 1
  end
  def self.initialize
    return
  end
  def foo=(v)
    return if v
    -> { return 1 }.call
    define_method(:x) { return 2 }
  end
  private
  private_class_method def self.baz; end
  def qux; end
end
class C
  def run
    super
  end
end
class D < B
  def initialize
  end
end
[1].each { X = 1 }
